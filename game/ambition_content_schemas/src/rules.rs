//! The `ambition_rules` schema: Ambition's own tuning, as data in its pack
//! (`assets/data/ambition_rules.ron`).

use ambition_content_pack::{lowered_rules, rules_schema, PreparedContentPack, SchemaRegistration};
use serde::Deserialize;

/// The authored FILE kind.
pub const AMBITION_RULES_SCHEMA: &str = "ambition_rules";

/// Ambition's own tuning.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AmbitionRules {
    pub boss_idle_bark: IdleBark,
    pub gnu_ton_duel: GnuTonDuelRules,
    /// The thrown items that hurt the body they strike, by held-item id. An
    /// item with no row lands and hurts nobody.
    pub thrown_impacts: std::collections::BTreeMap<String, ThrownImpact>,
    pub day: Day,
    /// The character a player starts as: a row of the pack's catalog.
    pub starting_character: String,
    /// The home character of each additional seat, in seat order.
    #[serde(default)]
    pub joining_characters: Vec<String>,
    /// The puzzles a room's switches complete by signal, by encounter id. A
    /// room's line starts one (`encounter.start encounter:<id>`); it
    /// completes when each of its signals came in (`encounter.signal
    /// encounter:<id> <signal>`), shows its banner and sets its flag. A pack
    /// with none leaves this out.
    #[serde(default)]
    pub signal_encounters: std::collections::BTreeMap<String, SignalEncounter>,
    /// How a quest's payout is shown.
    pub quest_payout: QuestPayout,
    pub cut_rope_victory: VictoryNpc,
    pub cut_rope_trap: CutRopeTrap,
    pub duel: Duel,
    pub dialog_look: DialogLook,
    pub overheard_look: OverheardLook,
    #[serde(default)]
    pub fia_aura: FiaAuraRules,
    /// The live energy field a look stands in, by the name of its sheet. The
    /// sheet's own art must not draw one.
    #[serde(default)]
    pub power_fields: std::collections::BTreeMap<String, PowerFieldLook>,
    /// Gate sickness: how many seconds of play a biological traveller is
    /// slowed after it comes out of a gate, by character id. A character with
    /// no row (a robot) is not affected. Story mechanics SM8.
    #[serde(default)]
    pub gate_sickness: std::collections::BTreeMap<String, GateSickness>,
    /// What gliding and free flight cost in Mana (story mechanics SM21).
    /// Absent: flight is free.
    #[serde(default)]
    pub flight_fuel: Option<FlightFuelRule>,
}

/// The Mana that flight costs a player's body.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightFuelRule {
    /// Mana a second while gliding.
    pub glide_per_sec: f32,
    /// Mana a second while toggled free flight is on.
    pub fly_per_sec: f32,
    /// Below this much Mana the body cannot glide or fly.
    pub reserve: f32,
}

/// The field to draw for each of Fia's sheets.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub enum FiaField {
    /// Show the rings when she takes guard and the red field when she strikes.
    Base,
    Hands(f32),
    Body(f32),
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiaAuraRules {
    pub sheets: std::collections::BTreeMap<String, FiaField>,
    /// In Ambition rooms, use the last entry whose flag is on.
    #[serde(default)]
    pub story_power: Vec<FiaStoryPower>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FiaStoryPower {
    pub flag: String,
    pub multiplier: f32,
}

/// A gate can slow a traveler. A story can also show a longer recovery.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateSickness {
    pub seconds: f32,
    #[serde(default)]
    pub recovery: Option<GateRecovery>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateRecovery {
    pub arrival: String,
    pub ends_on: Vec<String>,
}

/// An energy field about a standing body. A length is a part of the body's
/// height, and a height is measured up from its feet. A colour is red, green
/// and blue, each 0 to 1.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerFieldLook {
    /// The dark heart of a wisp.
    pub shadow: [f32; 3],
    /// From the outside of a line to its middle.
    pub halo: [f32; 3],
    pub flame: [f32; 3],
    pub bright: [f32; 3],
    pub core: [f32; 3],
    /// Opacity of the whole field.
    pub strength: f32,
    /// Seconds from one beat to the next.
    pub beat_seconds: f32,
    /// How far the field reaches to each side.
    pub reach: f32,
    /// How much its lines shake.
    pub turbulence: f32,
    /// The Lorenz attractor behind the body.
    pub attractor: AttractorLook,
    /// The flames that rise on each side.
    pub wisps_per_side: u8,
    /// Opacity of the dark heart of a wisp.
    pub wisp_shadow: f32,
    /// Rings about the body, half behind it and half in front.
    pub rings: Vec<RingLook>,
    /// Two tall loops on each side, behind the body.
    #[serde(default)]
    pub lobes: bool,
    /// Rays about the head. 0 draws no crown.
    #[serde(default)]
    pub crown_rays: u8,
    pub sparks: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttractorLook {
    /// The height of its middle.
    pub height: f32,
    /// Half its width, and half its height.
    pub half: (f32, f32),
    /// Lights that run along it.
    pub packets: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RingLook {
    pub height: f32,
    pub radius: f32,
    /// How much higher one side is than the other, over the radius.
    pub tilt: f32,
    /// Width of its lines, 1 is usual.
    pub width: f32,
    /// Turns a second of the light that runs round it.
    pub turns_per_second: f32,
}

impl PowerFieldLook {
    fn problem(&self) -> Option<&'static str> {
        if !(0.0..=1.0).contains(&self.strength) {
            return Some("`strength` must be between 0 and 1");
        }
        if self.beat_seconds < 0.1 {
            return Some("`beat_seconds` must be at least 0.1");
        }
        if !(0.05..=1.5).contains(&self.reach) || self.rings.iter().any(|ring| !(0.02..=1.5).contains(&ring.radius)) {
            return Some("a reach or a radius must be a part of the body's height, up to 1.5");
        }
        (self.wisps_per_side > 12 || self.crown_rays > 24 || self.sparks > 64 || self.attractor.packets > 12 || self.rings.len() > 6)
            .then_some("too many wisps, rays, sparks, packets or rings to draw each frame")
    }
}

/// The caption of a conversation that the listener can pass.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverheardLook {
    pub panel: [f32; 3],
    pub ink: [f32; 3],
    pub opacity: f32,
    pub width_fraction: f32,
    pub max_width: f32,
    pub portrait: f32,
    pub font_scale: f32,
    pub bracket: f32,
    pub fade_s: f32,
    pub slide: f32,
}

/// The colours of Ambition's dialogue box. Each is red, green and blue, each
/// 0 to 1.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogLook {
    pub panel: [f32; 3],
    pub panel_edge: [f32; 3],
    /// The words that are said.
    pub body_ink: [f32; 3],
    /// The input hint at the foot of the box.
    pub hint_ink: [f32; 3],
    pub speaker_ink: [f32; 3],
    pub portrait_edge: [f32; 3],
    /// The letters a portrait shows when it has no art.
    pub monogram_ink: [f32; 3],
    /// The line over a long list of choices that says which part shows.
    pub scroll_ink: [f32; 3],
    pub scroll_track: [f32; 3],
    pub scroll_thumb: [f32; 3],
    pub selected_choice: ChoiceLook,
    pub choice: ChoiceLook,
    /// The colours a portrait with no art can have behind its letters; the
    /// speaker's name chooses one.
    pub placeholder_accents: Vec<[f32; 3]>,
}

/// The look of one row of choices.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceLook {
    pub fill: [f32; 3],
    pub ink: [f32; 3],
    pub edge: [f32; 3],
}

impl DialogLook {
    fn problems(&self, problems: &mut Vec<String>) {
        let mut colours = vec![
            ("panel", self.panel),
            ("panel_edge", self.panel_edge),
            ("body_ink", self.body_ink),
            ("hint_ink", self.hint_ink),
            ("speaker_ink", self.speaker_ink),
            ("portrait_edge", self.portrait_edge),
            ("monogram_ink", self.monogram_ink),
            ("scroll_ink", self.scroll_ink),
            ("scroll_track", self.scroll_track),
            ("scroll_thumb", self.scroll_thumb),
        ];
        for (row, look) in [("selected_choice", self.selected_choice), ("choice", self.choice)] {
            colours.extend([(row, look.fill), (row, look.ink), (row, look.edge)]);
        }
        let accents = self.placeholder_accents.iter().map(|accent| ("placeholder_accents", *accent));
        for (field, colour) in colours.into_iter().chain(accents) {
            if !colour.iter().all(|part| (0.0..=1.0).contains(part)) {
                problems.push(format!("`dialog_look.{field}` has {colour:?}; each part is 0 to 1"));
            }
        }
        if self.placeholder_accents.is_empty() {
            problems.push("`dialog_look.placeholder_accents` is empty; a portrait with no art has a colour".to_string());
        }
    }
}

/// The trap over the Smirking Behemoth: what hangs from the rope, and the
/// show when it lands on him.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutRopeTrap {
    /// What hangs from the rope, in the order the room's replays take them.
    /// A session starts on the first.
    pub heavy_objects: Vec<HeavyObject>,
    /// The banner when it lands on him; `{object}` is the name of what fell.
    pub flattened_banner: String,
    /// How long that banner stays (seconds).
    pub banner_seconds: f32,
    /// Seconds between two sparks on the rope while it waits to be cut.
    pub rope_spark_seconds: f32,
    pub effects: CutRopeEffects,
}

/// How the trap looks: the shards of the cut, the sparks on the rope while
/// it waits, and the show when the object lands on him.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CutRopeEffects {
    pub cut: Burst,
    pub rope_sparks: RopeSparks,
    pub landing: Landing,
}

/// A burst of particles.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burst {
    pub count: u32,
    /// Px per second.
    pub speed: f32,
    /// Red, green, blue and alpha, each 0 to 1.
    pub color: [f32; 4],
}

/// The sparks on the rope while it waits to be cut.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RopeSparks {
    /// The effect rows the sparks play, in turn.
    pub effects: Vec<String>,
    pub scale: f32,
    /// How wide the band across the rope is that a spark is in (px).
    pub across_px: f32,
    /// How far above the rope's centre a spark is: the least and the most (px).
    pub above_px: (f32, f32),
    /// How far a spark moves toward the boss: a share of how far he is from
    /// the rope, up to `pull_reach_px` of that distance.
    pub pull_share: f32,
    pub pull_reach_px: f32,
}

/// The show when the object lands on him.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landing {
    pub explosion_scale: f32,
    pub fireworks: Fireworks,
    pub sparks: Burst,
}

/// Fireworks around a point.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fireworks {
    pub count: u32,
    /// The width and height of the area they go off in (px).
    pub spread: (f32, f32),
    pub seconds: f32,
}

impl Burst {
    /// What is wrong with the burst at `field`.
    fn problems(&self, field: &str, problems: &mut Vec<String>) {
        if self.count == 0 {
            problems.push(format!("`{field}.count` is 0; a burst has a particle"));
        }
        if !(self.speed.is_finite() && self.speed >= 0.0) {
            problems.push(format!("`{field}.speed` is {}; it is finite and not negative", self.speed));
        }
        if !self.color.iter().all(|part| (0.0..=1.0).contains(part)) {
            problems.push(format!("`{field}.color` is {:?}; each part is 0 to 1", self.color));
        }
    }
}

impl CutRopeEffects {
    fn problems(&self, problems: &mut Vec<String>) {
        self.cut.problems("cut_rope_trap.effects.cut", problems);
        self.landing.sparks.problems("cut_rope_trap.effects.landing.sparks", problems);
        let sparks = &self.rope_sparks;
        if sparks.effects.is_empty() || sparks.effects.iter().any(|effect| effect.trim().is_empty()) {
            problems.push(format!(
                "`cut_rope_trap.effects.rope_sparks.effects` is {:?}; it names one effect row or more",
                sparks.effects
            ));
        }
        let fireworks = self.landing.fireworks;
        for (field, value) in [
            ("rope_sparks.scale", sparks.scale),
            ("landing.explosion_scale", self.landing.explosion_scale),
            ("landing.fireworks.seconds", fireworks.seconds),
        ] {
            if !(value.is_finite() && value > 0.0) {
                problems.push(format!("`cut_rope_trap.effects.{field}` is {value}; it is finite and more than 0"));
            }
        }
        for (field, value) in [
            ("rope_sparks.across_px", sparks.across_px),
            ("rope_sparks.pull_share", sparks.pull_share),
            ("rope_sparks.pull_reach_px", sparks.pull_reach_px),
            ("landing.fireworks.spread.0", fireworks.spread.0),
            ("landing.fireworks.spread.1", fireworks.spread.1),
        ] {
            if !(value.is_finite() && value >= 0.0) {
                problems.push(format!("`cut_rope_trap.effects.{field}` is {value}; it is finite and not negative"));
            }
        }
        let (least, most) = sparks.above_px;
        if !(least.is_finite() && most.is_finite() && least <= most) {
            problems.push(format!(
                "`cut_rope_trap.effects.rope_sparks.above_px` is {:?}; the least is not more than the most",
                sparks.above_px
            ));
        }
        if fireworks.count == 0 {
            problems.push("`cut_rope_trap.effects.landing.fireworks.count` is 0; a show has a firework".to_string());
        }
    }
}

/// One thing the rope can hold.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeavyObject {
    /// The prop sheet it is drawn with (`prop_sheets.ron`).
    pub prop: String,
    /// Its name: the banner says it, and the dialogue asks for it
    /// (`cut_rope_heavy_object_is("anvil")`).
    pub name: String,
}

impl CutRopeTrap {
    /// The heavy object the cycle's `index` names: the list wraps.
    pub fn heavy_object(&self, index: usize) -> &HeavyObject {
        &self.heavy_objects[index % self.heavy_objects.len()]
    }
}

/// The spectator duel: fighters that hold a grudge against each other. The
/// arena room stages them each time its contents are staged, and the
/// `<<duel>>` dialogue command stages them beside the player.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duel {
    /// The level id of the arena room.
    pub room: String,
    /// The duel's centre in the arena: this far right of where the player
    /// arrives, in px, so the fight is on the screen at once.
    pub arena_offset_x: f32,
    /// The duel's centre for `<<duel>>`: this far in front of the player, in px.
    pub beside_player_x: f32,
    pub fighters: Vec<DuelFighter>,
}

/// One fighter of the spectator duel.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuelFighter {
    /// Its feature id, unique in the room.
    pub id: String,
    /// The character it is: a row of the pack's catalog. Its art, its
    /// hitbox and its shown name come from that row.
    pub character: String,
    /// The custom brain that decides its moves.
    pub brain: String,
    /// Its position from the duel's centre, and its half size, in px.
    pub offset: (f32, f32),
    pub half_size: (f32, f32),
    /// The id of the fighter it fights. The grudge, not a hostile faction,
    /// makes the pair fight, so neither aims at the player.
    pub grudge_against: String,
}

/// The NPC that comes out of the Smirking Behemoth when it dies.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VictoryNpc {
    /// The name it shows. The speaker of its dialogue is written in the
    /// Yarn file, so an edit here does not change that text.
    pub name: String,
    /// The dialogue node it starts when the player talks to it.
    pub dialogue: String,
    /// Its box, in px. Its feet stand on the bottom of the boss's box.
    pub width: f32,
    pub height: f32,
}

/// A puzzle completed by signals: the signals that complete it, its banner,
/// and the save flag that remembers it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalEncounter {
    /// The puzzle completes when each of these signals came in. The level's
    /// switches send them (`encounter.signal encounter:<id> <signal>`).
    pub signals: Vec<String>,
    /// The banner when it completes, and how long it stays (seconds).
    pub banner: String,
    pub banner_seconds: f32,
    /// The save flag set when it completes. A save that holds it builds the
    /// puzzle completed.
    pub flag: String,
}

/// How a quest's payout is shown. The banner's words are each quest's own
/// (`quests.ron`); how long it stays is one rule for all of them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestPayout {
    /// How long the payout banner stays (seconds).
    pub banner_seconds: f32,
}

/// Ambition's day: how long it is, the hour each phase begins at, the hour a
/// session begins at, and the light over a sunlit room by the hour.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    /// Sim seconds in one whole day.
    pub length_seconds: f32,
    pub morning_at: f32,
    pub day_at: f32,
    pub evening_at: f32,
    pub night_at: f32,
    pub start_hour: f32,
    /// The veil over a sunlit room: (hour, (r, g, b, a)) in sRGB, in the
    /// order of the hours. Between two keys the veil blends.
    pub daylight: Vec<(f32, (f32, f32, f32, f32))>,
    /// When it rains, by the name of the climate.
    #[serde(default)]
    pub weather: std::collections::BTreeMap<String, Weather>,
}

/// How it rains in one place (`ambition_time::weather::Climate`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weather {
    /// The room themes that are under this sky. Each must be under the light
    /// of the hour too.
    pub themes: Vec<String>,
    /// The themes of the rooms that this rain is heard in, on the roof.
    pub roofs: Vec<String>,
    /// How often a quarter of a day has rain, from 0 to 1.
    pub chance: f32,
    /// How many hours it rains, at least and at most (6).
    pub hours: (u32, u32),
    pub strength: (f32, f32),
    /// How many of the rains are storms, from 0 to 1.
    pub storms: f32,
    /// The side that the wind blows to: -1 or 1.
    pub wind: f32,
    /// This many days from the start of a game have no rain.
    pub dry_days: u32,
}

/// What one kind of thrown item does to a body it strikes.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrownImpact {
    /// At or above this speed (px/s) the item hurts what it strikes.
    pub min_speed: f32,
    pub damage: i32,
    /// The fraction of its speed the item keeps, reversed, when it strikes.
    pub rebound: f32,
    /// The most of `min_speed` the rebound may be. Under 1, so however fast
    /// the item arrived, it leaves under the bar and does not strike the same
    /// body on the next tick.
    pub rebound_cap: f32,
}

/// How often an active boss says an idle line.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdleBark {
    /// The mean time between two idle lines, in seconds.
    pub base_seconds: f32,
    /// Each interval is the mean plus or minus at most this, in seconds.
    pub jitter_seconds: f32,
}

/// How a move of the fighter `npc_gnu_ton` is made for the duel on the
/// giant's back (`bosses::gnu_ton::duel`).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GnuTonDuelRules {
    /// The table's damage at and over which a move is a heavy one.
    pub heavy_damage: i32,
    /// What a move under `heavy_damage` does in the main game.
    pub light: DuelStrike,
    /// What a move at or over `heavy_damage` does in the main game.
    pub heavy: DuelStrike,
    /// A move's reach is larger by this on the giant.
    pub reach: f32,
    /// A volume with its middle at or over this height (up is negative) is
    /// over his head; the others are put down at the player's height.
    pub overhead: f32,
    /// The height a volume that is not over his head is put at.
    pub at_the_player: f32,
    /// A volume that is put down is at least this tall, as a half height.
    pub least_half_height: f32,
    /// A volume over his head is moved up by this (its middle's height is
    /// multiplied), and its half height grows by `overhead_grow`.
    pub overhead_rise: f32,
    pub overhead_grow: f32,
    /// The reach of his book about his body, in the fighter's units: a move
    /// that calls the fist of his giant strikes here instead.
    pub book: DuelVolume,
    /// The fighter-brain rung (1..=9) of the scholar while the shared fighter
    /// controls him.
    pub fighter_level: u8,
}

/// A box about a body: its middle's offset and its half size.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuelVolume {
    pub offset: (f32, f32),
    pub half_extents: (f32, f32),
}

/// A duel move's effect in the main game.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuelStrike {
    /// Hearts of damage.
    pub hearts: i32,
    /// The fixed launch (a boss's strike is 1.25).
    pub launch: f32,
}

impl AmbitionRules {
    /// Each value the game cannot use, named by its field.
    fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let aura = &self.fia_aura;
        for (sheet, field) in &aura.sheets {
            let value = match field {
                FiaField::Base => continue,
                FiaField::Hands(level) | FiaField::Body(level) => level,
            };
            if !(0.0..=1.6).contains(value) {
                problems.push(format!("`fia_aura.sheets.{sheet}` must be between 0 and 1.6"));
            }
        }
        for (look, field) in &self.power_fields {
            if let Some(problem) = field.problem() {
                problems.push(format!("`power_fields.{look}`: {problem}"));
            }
        }
        for entry in &aura.story_power {
            if entry.flag.trim().is_empty() || !(0.0..=2.0).contains(&entry.multiplier) {
                problems.push(format!("`fia_aura.story_power` needs a flag and a multiplier between 0 and 2: {entry:?}"));
            }
        }
        for (id, impact) in &self.thrown_impacts {
            if !(impact.min_speed.is_finite() && impact.min_speed > 0.0) {
                problems.push(format!(
                    "`thrown_impacts.{id}.min_speed` is {}; it is a finite speed more than 0",
                    impact.min_speed
                ));
            }
            if impact.damage < 1 {
                problems.push(format!("`thrown_impacts.{id}.damage` is {}; a row that hurts deals at least 1", impact.damage));
            }
            if !(impact.rebound.is_finite() && (0.0..=1.0).contains(&impact.rebound)) {
                problems.push(format!(
                    "`thrown_impacts.{id}.rebound` is {}; it is the fraction of its speed the item keeps, 0 to 1",
                    impact.rebound
                ));
            }
            if !(impact.rebound_cap.is_finite() && (0.0..1.0).contains(&impact.rebound_cap)) {
                problems.push(format!(
                    "`thrown_impacts.{id}.rebound_cap` is {}; at 1 or more the rebound can reach the bar and strike the same body again",
                    impact.rebound_cap
                ));
            }
        }
        let bark = self.boss_idle_bark;
        if !(bark.base_seconds.is_finite() && bark.jitter_seconds.is_finite() && bark.jitter_seconds >= 0.0) {
            problems.push(format!(
                "`boss_idle_bark` is {bark:?}; both are finite seconds and the jitter is not negative"
            ));
        } else if bark.base_seconds - bark.jitter_seconds <= 0.0 {
            problems.push(format!(
                "`boss_idle_bark.base_seconds` {} less `jitter_seconds` {} is not more than 0: \
                 an interval could be zero or negative, so a boss would bark each frame",
                bark.base_seconds, bark.jitter_seconds
            ));
        }
        let duel = self.gnu_ton_duel;
        if duel.heavy_damage < 1 {
            problems.push(format!("`gnu_ton_duel.heavy_damage` is {}; it is at least 1", duel.heavy_damage));
        }
        for (field, strike) in [("light", duel.light), ("heavy", duel.heavy)] {
            if strike.hearts < 0 || !(strike.launch.is_finite() && strike.launch >= 0.0) {
                problems.push(format!(
                    "`gnu_ton_duel.{field}` is {strike:?}; hearts are not negative and the launch is finite and not negative"
                ));
            }
        }
        for (field, value) in [
            ("reach", duel.reach),
            ("least_half_height", duel.least_half_height),
            ("overhead_rise", duel.overhead_rise),
            ("overhead_grow", duel.overhead_grow),
            ("book.half_extents.0", duel.book.half_extents.0),
            ("book.half_extents.1", duel.book.half_extents.1),
        ] {
            if !(value.is_finite() && value > 0.0) {
                problems.push(format!("`gnu_ton_duel.{field}` is {value}; it is finite and more than 0"));
            }
        }
        if self.starting_character.trim().is_empty() {
            problems.push("`starting_character` is empty; a player starts as a character of the catalog".to_string());
        }
        for (id, puzzle) in &self.signal_encounters {
            let at = format!("signal_encounters.{id}");
            if id.trim().is_empty() || id.contains(char::is_whitespace) {
                problems.push(format!("`signal_encounters` names `{id}`; an encounter id is one word"));
            }
            if puzzle.signals.is_empty() {
                problems.push(format!("`{at}.signals` is empty; the puzzle would complete when it starts"));
            }
            for (index, signal) in puzzle.signals.iter().enumerate() {
                if signal.trim().is_empty() || signal.contains(char::is_whitespace) {
                    problems.push(format!("`{at}.signals[{index}]` is `{signal}`; a signal is one word"));
                }
                if puzzle.signals[..index].contains(signal) {
                    problems.push(format!("`{at}.signals[{index}]` repeats `{signal}`"));
                }
            }
            if !(puzzle.banner_seconds.is_finite() && puzzle.banner_seconds > 0.0) {
                problems.push(format!("`{at}.banner_seconds` is {}; a banner stays a while", puzzle.banner_seconds));
            }
            if puzzle.flag.trim().is_empty() || puzzle.flag.contains(char::is_whitespace) {
                problems.push(format!("`{at}.flag` is `{}`; a flag is one word", puzzle.flag));
            }
        }
        let trap = &self.cut_rope_trap;
        if trap.heavy_objects.is_empty() {
            problems.push("`cut_rope_trap.heavy_objects` is empty; the rope holds something".to_string());
        }
        for (index, object) in trap.heavy_objects.iter().enumerate() {
            if object.prop.trim().is_empty() || object.name.trim().is_empty() {
                problems.push(format!("`cut_rope_trap.heavy_objects[{index}]` has no prop or no name"));
            }
            if trap.heavy_objects[..index].iter().any(|before| before.name == object.name) {
                problems.push(format!(
                    "`cut_rope_trap.heavy_objects[{index}].name` repeats `{}`; the dialogue tells them apart by name",
                    object.name
                ));
            }
        }
        for (field, value) in [("cut_rope_trap.banner_seconds", trap.banner_seconds), ("cut_rope_trap.rope_spark_seconds", trap.rope_spark_seconds)] {
            if !(value.is_finite() && value > 0.0) {
                problems.push(format!("`{field}` is {value}; it is finite and more than 0"));
            }
        }
        trap.effects.problems(&mut problems);
        self.dialog_look.problems(&mut problems);
        let strip = &self.overheard_look;
        if strip.panel.iter().chain(&strip.ink).chain([&strip.opacity, &strip.width_fraction])
            .any(|c| !(0.0..=1.0).contains(c)) {
            problems.push("Use values from 0 to 1 for the caption colours, opacity and width fraction.".into());
        }
        if [strip.width_fraction, strip.max_width, strip.portrait, strip.font_scale, strip.bracket, strip.fade_s]
            .iter().any(|n| !n.is_finite() || *n <= 0.0) || !strip.slide.is_finite() {
            problems.push("Use positive dimensions and fade time for the caption and a finite slide distance.".into());
        }
        let payout = self.quest_payout.banner_seconds;
        if !(payout.is_finite() && payout > 0.0) {
            problems.push(format!("`quest_payout.banner_seconds` is {payout}; a banner stays a while"));
        }
        let victory = &self.cut_rope_victory;
        if victory.name.trim().is_empty() {
            problems.push("`cut_rope_victory.name` is empty; the NPC shows a name".to_string());
        }
        if victory.dialogue.trim().is_empty() || victory.dialogue.contains(char::is_whitespace) {
            problems.push(format!("`cut_rope_victory.dialogue` is `{}`; a dialogue node is one word", victory.dialogue));
        }
        for (field, value) in [("width", victory.width), ("height", victory.height)] {
            if !(value.is_finite() && value > 0.0) {
                problems.push(format!("`cut_rope_victory.{field}` is {value}; it is finite and more than 0"));
            }
        }
        let spectator = &self.duel;
        if spectator.room.trim().is_empty() {
            problems.push("`duel.room` is empty; the duel is staged in a room".to_string());
        }
        for (field, value) in [("arena_offset_x", spectator.arena_offset_x), ("beside_player_x", spectator.beside_player_x)] {
            if !value.is_finite() {
                problems.push(format!("`duel.{field}` is {value}; it is finite"));
            }
        }
        if spectator.fighters.len() < 2 {
            problems.push(format!("`duel.fighters` has {} fighters; a duel has two or more", spectator.fighters.len()));
        }
        for (index, fighter) in spectator.fighters.iter().enumerate() {
            for (field, value) in [("id", &fighter.id), ("character", &fighter.character), ("brain", &fighter.brain)] {
                if value.trim().is_empty() {
                    problems.push(format!("`duel.fighters[{index}].{field}` is empty"));
                }
            }
            if spectator.fighters[..index].iter().any(|other| other.id == fighter.id) {
                problems.push(format!("`duel.fighters[{index}].id` repeats `{}`", fighter.id));
            }
            if fighter.grudge_against == fighter.id || !spectator.fighters.iter().any(|other| other.id == fighter.grudge_against) {
                problems.push(format!(
                    "`duel.fighters[{index}].grudge_against` is `{}`; it names another fighter of the duel",
                    fighter.grudge_against
                ));
            }
            if !(fighter.offset.0.is_finite() && fighter.offset.1.is_finite()) {
                problems.push(format!("`duel.fighters[{index}].offset` is {:?}; it is finite", fighter.offset));
            }
            let (w, h) = fighter.half_size;
            if !(w.is_finite() && w > 0.0 && h.is_finite() && h > 0.0) {
                problems.push(format!("`duel.fighters[{index}].half_size` is {:?}; each is finite and more than 0", fighter.half_size));
            }
        }
        let day = &self.day;
        if !(day.length_seconds.is_finite() && day.length_seconds > 0.0) {
            problems.push(format!("`day.length_seconds` is {}; a day lasts a while", day.length_seconds));
        }
        let hours = [
            ("morning_at", day.morning_at),
            ("day_at", day.day_at),
            ("evening_at", day.evening_at),
            ("night_at", day.night_at),
            ("start_hour", day.start_hour),
        ];
        for (field, hour) in hours {
            if !(hour.is_finite() && (0.0..24.0).contains(&hour)) {
                problems.push(format!("`day.{field}` is {hour}; it is an hour from 0 to under 24"));
            }
        }
        if !(day.morning_at < day.day_at && day.day_at < day.evening_at && day.evening_at < day.night_at) {
            problems.push(format!(
                "`day`'s phases begin at {}, {}, {} and {}; morning, day, evening and night begin in that order",
                day.morning_at, day.day_at, day.evening_at, day.night_at
            ));
        }
        for (name, weather) in &day.weather {
            let part = |value: f32| (0.0..=1.0).contains(&value);
            if weather.themes.is_empty() {
                problems.push(format!("`day.weather.{name}` is over no theme"));
            }
            if !(part(weather.chance) && part(weather.storms) && part(weather.strength.0) && part(weather.strength.1) && weather.strength.0 <= weather.strength.1) {
                problems.push(format!("`day.weather.{name}` has a chance or a strength that is not from 0 to 1"));
            }
            if !(1 <= weather.hours.0 && weather.hours.0 <= weather.hours.1 && weather.hours.1 <= 6) {
                problems.push(format!("`day.weather.{name}.hours` is {:?}; it rains for 1 to 6 hours", weather.hours));
            }
        }
        for (index, (hour, (r, g, b, a))) in day.daylight.iter().enumerate() {
            if !(hour.is_finite() && (0.0..=24.0).contains(hour)) || index > 0 && *hour <= day.daylight[index - 1].0 {
                problems.push(format!("`day.daylight[{index}]` is at hour {hour}; the keys are hours from 0 to 24, each after the one before"));
            }
            if ![r, g, b, a].iter().all(|c| c.is_finite() && (0.0..=1.0).contains(*c)) {
                problems.push(format!("`day.daylight[{index}]`'s colour is {:?}; each part is from 0 to 1", (r, g, b, a)));
            }
        }
        if day.daylight.is_empty() {
            problems.push("`day.daylight` is empty; a sunlit room has a veil at every hour".to_string());
        }
        for (field, value) in [
            ("overhead", duel.overhead),
            ("at_the_player", duel.at_the_player),
            ("book.offset.0", duel.book.offset.0),
            ("book.offset.1", duel.book.offset.1),
        ] {
            if !value.is_finite() {
                problems.push(format!("`gnu_ton_duel.{field}` is {value}; it is a finite height"));
            }
        }
        problems
    }
}

/// The schema.
pub fn ambition_rules_schema() -> SchemaRegistration {
    rules_schema::<AmbitionRules>(
        AMBITION_RULES_SCHEMA,
        1,
        crate::AMBITION_CAPABILITY,
        "Ambition's own tuning: the idle bark cadence of a boss, how the GNU-ton \
         duel makes a fighter's move for the giant's back, and how an African \
         swallow fetches and drops a coconut.",
        AmbitionRules::problems,
    )
}

/// The tuning the pack states, or `None` when it has no `ambition_rules`
/// source.
pub fn lowered_ambition_rules(pack: &PreparedContentPack) -> Option<AmbitionRules> {
    lowered_rules::<AmbitionRules>(pack, AMBITION_RULES_SCHEMA).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> AmbitionRules {
        AmbitionRules {
            gate_sickness: Default::default(),
            flight_fuel: None,
            boss_idle_bark: IdleBark { base_seconds: 7.0, jitter_seconds: 3.0 },
            gnu_ton_duel: GnuTonDuelRules {
                heavy_damage: 12,
                light: DuelStrike { hearts: 1, launch: 1.0 },
                heavy: DuelStrike { hearts: 2, launch: 1.7 },
                reach: 1.3,
                overhead: -30.0,
                at_the_player: 24.0,
                least_half_height: 30.0,
                overhead_rise: 1.6,
                overhead_grow: 1.5,
                book: DuelVolume { offset: (42.0, -4.0), half_extents: (30.0, 24.0) },
                fighter_level: 7,
            },
            thrown_impacts: [(
                "coconut".to_string(),
                ThrownImpact { min_speed: 240.0, damage: 2, rebound: 0.3, rebound_cap: 0.8 },
            )]
            .into(),
            day: Day {
                length_seconds: 1440.0,
                morning_at: 5.0,
                day_at: 10.0,
                evening_at: 17.0,
                night_at: 21.0,
                start_hour: 8.0,
                daylight: vec![(0.0, (0.05, 0.08, 0.26, 0.86)), (10.0, (1.0, 1.0, 1.0, 0.0))],
                weather: Default::default(),
            },
            starting_character: "player_robot_v3".to_string(),
            joining_characters: Vec::new(),
            signal_encounters: [(
                "probe".to_string(),
                SignalEncounter {
                    signals: vec!["gravity_down".to_string()],
                    banner: "done".to_string(),
                    banner_seconds: 4.0,
                    flag: "probe_done".to_string(),
                },
            )]
            .into(),
            quest_payout: QuestPayout { banner_seconds: 3.0 },
            fia_aura: FiaAuraRules::default(),
            power_fields: Default::default(),
            cut_rope_trap: CutRopeTrap {
                heavy_objects: vec![HeavyObject { prop: "cut_rope_anvil".to_string(), name: "anvil".to_string() }],
                flattened_banner: "flattened by a {object}".to_string(),
                banner_seconds: 2.8,
                rope_spark_seconds: 0.22,
                effects: CutRopeEffects {
                    cut: Burst { count: 14, speed: 160.0, color: [0.90, 0.82, 0.58, 0.78] },
                    rope_sparks: RopeSparks {
                        effects: vec!["starburst".to_string()],
                        scale: 0.48,
                        across_px: 44.0,
                        above_px: (16.0, 74.0),
                        pull_share: 0.18,
                        pull_reach_px: 80.0,
                    },
                    landing: Landing {
                        explosion_scale: 1.25,
                        fireworks: Fireworks { count: 18, spread: (420.0, 280.0), seconds: 2.75 },
                        sparks: Burst { count: 28, speed: 260.0, color: [0.84, 0.95, 1.0, 0.86] },
                    },
                },
            },
            cut_rope_victory: VictoryNpc {
                name: "The Rope Appreciator".to_string(),
                dialogue: "smirking_behemoth_victory_npc".to_string(),
                width: 28.0,
                height: 48.0,
            },
            overheard_look: OverheardLook {
                panel: [0.1; 3], ink: [1.0; 3], opacity: 0.72, width_fraction: 0.62, max_width: 760.0,
                portrait: 56.0, font_scale: 0.9, bracket: 3.0, fade_s: 0.15, slide: 12.0,
            },
            dialog_look: DialogLook {
                panel: [0.035, 0.025, 0.045],
                panel_edge: [0.86, 0.67, 0.25],
                body_ink: [0.98, 0.96, 0.90],
                hint_ink: [0.72, 0.69, 0.78],
                speaker_ink: [1.0, 0.88, 0.52],
                portrait_edge: [0.96, 0.84, 0.48],
                monogram_ink: [1.0, 0.96, 0.82],
                scroll_ink: [0.78, 0.73, 0.82],
                scroll_track: [0.12, 0.09, 0.15],
                scroll_thumb: [0.86, 0.67, 0.25],
                selected_choice: ChoiceLook { fill: [0.88, 0.69, 0.27], ink: [0.12, 0.06, 0.10], edge: [1.0, 0.90, 0.58] },
                choice: ChoiceLook { fill: [0.09, 0.055, 0.105], ink: [0.94, 0.90, 0.96], edge: [0.28, 0.20, 0.32] },
                placeholder_accents: vec![[0.17, 0.26, 0.42]],
            },
            duel: Duel {
                room: "duel_arena".to_string(),
                arena_offset_x: 360.0,
                beside_player_x: 220.0,
                fighters: [("a", "b"), ("b", "a")]
                    .map(|(id, foe)| DuelFighter {
                        id: id.to_string(),
                        character: "fixture".to_string(),
                        brain: "fixture".to_string(),
                        offset: (0.0, 0.0),
                        half_size: (14.0, 23.0),
                        grudge_against: foe.to_string(),
                    })
                    .to_vec(),
            },
        }
    }

    #[test]
    fn a_value_the_game_cannot_use_is_named_by_its_field() {
        assert!(rules().problems().is_empty(), "{:?}", rules().problems());
        let mut barks_each_frame = rules();
        barks_each_frame.boss_idle_bark.jitter_seconds = 7.0;
        let problems = barks_each_frame.problems();
        assert!(problems.iter().any(|problem| problem.contains("boss_idle_bark.base_seconds")), "{problems:?}");
        let mut no_reach = rules();
        no_reach.gnu_ton_duel.reach = 0.0;
        let problems = no_reach.problems();
        assert!(problems.iter().any(|problem| problem.contains("gnu_ton_duel.reach")), "{problems:?}");
        let mut slow = rules();
        slow.thrown_impacts.insert(
            "coconut".to_string(),
            ThrownImpact { min_speed: f32::NAN, damage: 2, rebound: 0.3, rebound_cap: 0.8 },
        );
        let problems = slow.problems();
        assert!(problems.iter().any(|problem| problem.contains("thrown_impacts.coconut.min_speed")), "{problems:?}");
        let mut strikes_twice = rules();
        strikes_twice.thrown_impacts.get_mut("coconut").unwrap().rebound_cap = 1.0;
        let problems = strikes_twice.problems();
        assert!(problems.iter().any(|problem| problem.contains("thrown_impacts.coconut.rebound_cap")), "{problems:?}");
        let mut flat = rules();
        flat.cut_rope_victory.height = 0.0;
        let problems = flat.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_victory.height")), "{problems:?}");
        let mut alone = rules();
        alone.duel.fighters[1].grudge_against = "b".to_string();
        let problems = alone.problems();
        assert!(problems.iter().any(|problem| problem.contains("duel.fighters[1].grudge_against")), "{problems:?}");
        let mut gone = rules();
        gone.quest_payout.banner_seconds = 0.0;
        let problems = gone.problems();
        assert!(problems.iter().any(|problem| problem.contains("quest_payout.banner_seconds")), "{problems:?}");
        let mut empty = rules();
        empty.cut_rope_trap.heavy_objects.clear();
        let problems = empty.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.heavy_objects")), "{problems:?}");
        let mut twins = rules();
        let first = twins.cut_rope_trap.heavy_objects[0].clone();
        twins.cut_rope_trap.heavy_objects.push(first);
        let problems = twins.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.heavy_objects[1].name")), "{problems:?}");
        let mut still = rules();
        still.cut_rope_trap.rope_spark_seconds = 0.0;
        let problems = still.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.rope_spark_seconds")), "{problems:?}");
        let mut dark = rules();
        dark.cut_rope_trap.effects.landing.sparks.color[3] = 1.5;
        let problems = dark.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.effects.landing.sparks.color")), "{problems:?}");
        let mut quiet = rules();
        quiet.cut_rope_trap.effects.rope_sparks.effects.clear();
        let problems = quiet.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.effects.rope_sparks.effects")), "{problems:?}");
        let mut glaring = rules();
        glaring.dialog_look.selected_choice.edge = [1.0, 2.0, 1.0];
        let problems = glaring.problems();
        assert!(problems.iter().any(|problem| problem.contains("dialog_look.selected_choice")), "{problems:?}");
        let mut no_accent = rules();
        no_accent.dialog_look.placeholder_accents.clear();
        let problems = no_accent.problems();
        assert!(problems.iter().any(|problem| problem.contains("dialog_look.placeholder_accents")), "{problems:?}");
        let mut upside_down = rules();
        upside_down.cut_rope_trap.effects.rope_sparks.above_px = (74.0, 16.0);
        let problems = upside_down.problems();
        assert!(problems.iter().any(|problem| problem.contains("cut_rope_trap.effects.rope_sparks.above_px")), "{problems:?}");
    }
}
