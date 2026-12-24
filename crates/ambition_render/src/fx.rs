//! Procedural visual effects for the sandbox.
//!
//! Particles are CPU-side Bevy sprite entities for now. Keeping this behind a
//! compact module gives us a later migration seam to GPU particles or Hanabi.

use ambition_platformer2d_core as ae;
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;
use ambition_vfx::vfx::FractureVisual;
use ambition_platformer2d_shared_tangle::lifecycle::RoomWrite;
use bevy::text::TextBounds;
use std::f32::consts::TAU;

use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_FX};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, AnimatedWorldSpriteTint, LiveRoomOf, LiveRooms, SessionSpawnScope,
    SpawnSessionScopedExt,
};
use ambition_sfx::{SfxId, SfxMessage, SfxWriter};
use ambition_sprite_sheet::character::CharacterAnimator;
use ambition_sprite_sheet::fx::AuthoredEffect;
use ambition_vfx::FxId;

use crate::rendering::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};

// The VFX message vocabulary lives in `ambition_vfx`, so a sim system can
// emit a cue without depending on this render module. Re-exported so
// `crate::fx::*` paths still resolve.
pub use ambition_vfx::vfx::{FireworksRequest, FxRequest, ParticleKind, SlashKind, VfxMessage};
use ambition_vfx::vfx::{HeartStyle, VfxInRoom, VfxWriter};

/// Resolve an effect from this App's selected content generation.
pub fn authored_effect_for(sprite_content: &ambition_sprite_sheet::SpriteContent, fx: FxId) -> Option<&AuthoredEffect> {
    ambition_sprite_sheet::baked_sheet_rons::current(sprite_content).effect_by_id(fx)
}

pub fn effect_cue(sprite_content: &ambition_sprite_sheet::SpriteContent, fx: FxId) -> Option<SfxId> {
    authored_effect_for(sprite_content, fx).map(|effect| SfxId::new(&effect.cue))
}

/// Say once, per id, that an effect named nothing.
///
/// Same policy as SFX: the vocabulary is open (a game may author effects the
/// engine does not know), so a miss is reported, not refused. Report once per
/// id, because a per-frame warning trains people to filter the channel. The
/// id is a one-way hash and a miss is by definition not a shipped row, so only
/// the hash can be printed.
fn note_effect_miss(sprite_content: &ambition_sprite_sheet::SpriteContent, fx: FxId) {
    use std::collections::HashSet;
    use std::sync::Mutex;
    static SEEN: std::sync::OnceLock<Mutex<HashSet<u64>>> = std::sync::OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    let first = seen
        .lock()
        .map(|mut set| set.insert(fx.hash()))
        .unwrap_or(false);
    if first {
        bevy::log::warn!(
            target: "crate::fx",
            "{fx} is not a row on any of the {} shipped FX sheets, so it draws a generic \
             particle burst instead of art; check the authored `Vfx {{ effect }}` id",
            ambition_sprite_sheet::fx::fx_sheets(sprite_content).len(),
        );
    }
}

fn rgba(r: f32, g: f32, b: f32, a: f32) -> Color {
    Color::srgba(r, g, b, a.clamp(0.0, 1.0))
}

#[derive(Component)]
#[require(AnimatedWorldSpriteTint)]
pub struct ParticleVisual {
    kind: ParticleKind,
    pos: ae::Vec2,
    vel: ae::Vec2,
    age: f32,
    lifetime: f32,
    radius: f32,
    rgba: [f32; 4],
    gravity: f32,
    drag: f32,
}

#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct ImpactVisual {
    pos: ae::Vec2,
    age: f32,
    duration: f32,
    radius: f32,
}

#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct EffectVisual {
    pos: ae::Vec2,
    age: f32,
    duration: f32,
    /// Who fades it out (its sheet's rule).
    fade: ambition_sprite_sheet::fx::FxFade,
}

/// An effect that rides a body ([`VfxMessage::EffectOn`]). The offset is
/// taken on its first update, from where it opened to where the body is drawn
/// then, and kept: the effect moves with the body, not toward it.
#[derive(Component)]
pub struct RidesBody {
    owner: Entity,
    offset: Option<ae::Vec2>,
}

#[derive(Component)]
pub struct FireworkSequence {
    /// The live room each burst of the sequence is drawn in.
    room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>,
    origin: ae::Vec2,
    age: f32,
    next_index: usize,
    schedule: Vec<FireworkBurstSpec>,
}

#[derive(Clone, Copy, Debug)]
pub struct FireworkBurstSpec {
    at: f32,
    offset: ae::Vec2,
    fx: FxId,
    scale: f32,
}

/// One floating line of speech. This struct is only the line's clock.
#[derive(Component)]
pub struct SpeechBubbleVisual {
    pos: ae::Vec2,
    speaker: Option<Entity>,
    age: f32,
    duration: f32,
}

const SPEECH_BUBBLE_DURATION: f32 = 2.2;
const SPEECH_BUBBLE_BASE_RISE: f32 = 14.0;
/// The alpha a bubble's text and its shadow are drawn at when the line is at
/// full strength. The placement pass multiplies the line's fade into these.
const SPEECH_BUBBLE_TEXT_ALPHA: f32 = 0.95;
const SPEECH_BUBBLE_OUTLINE_ALPHA: f32 = 0.88;

/// One ember of the live blink-destination indicator: a small rotating ring
/// at the predicted landing while blink is held, one ring for each blinking
/// body. Despawned on release or when blink is gated.
#[derive(Component)]
#[require(crate::rendering::WorldSprite)]
pub struct BlinkPreviewVisual {
    /// The reticle this ember belongs to, by its index in
    /// `BlinkPreviewFact::reticles`.
    #[allow(dead_code)]
    ring: usize,
    /// Phase offset around the ring, in radians, so the ring keeps its shape
    /// while it spins. Read by `update_blink_preview`. `allow(dead_code)`
    /// because a feature-stripped dependency build compiles that reader out,
    /// and CI uses `-D warnings` for every config.
    #[allow(dead_code)]
    angle_offset: f32,
}

/// Fan out effect requests into the visual and audio message channels.
/// Simulation code writes one [`FxRequest`] instead of pairing a
/// `VfxMessage::Effect` with its cue. Headless tests can ignore the render and
/// audio backends.
pub fn process_fx_requests(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut requests: MessageReader<FxRequest>,
    mut vfx: VfxWriter,
    mut sfx: SfxWriter,
) {
    for request in requests.read() {
        // The requester's pose: the route a move's committed facing takes to
        // the art.
        let effect = match request.follows {
            Some(owner) => VfxMessage::EffectOn {
                owner,
                pos: request.pos,
                fx: request.fx,
                scale: request.scale,
                pose: request.pose,
            },
            None => VfxMessage::Effect {
                pos: request.pos,
                fx: request.fx,
                scale: request.scale,
                pose: request.pose,
            },
        };
        vfx.write_in(request.room, effect);
        // The override if there is one, otherwise the cue that the effect's
        // name addresses. `unscoped` is the default: the active context's
        // primary source decides.
        let cue = match request.sfx {
            ambition_vfx::FxSound::Paired => effect_cue(&sprite_content, request.fx),
            ambition_vfx::FxSound::Cue(id) => Some(id),
            ambition_vfx::FxSound::Silent => None,
        };
        if let Some(id) = cue {
            let play = SfxMessage::Play {
                id,
                emitter: (request.pos).into(),
            };
            // Heard in the room the effect is drawn in.
            let mut sfx = sfx.in_space(ambition_vfx::sfx_space(request.room));
            if request.source.is_unscoped() {
                sfx.write(play);
            } else {
                sfx.write_from(request.source.clone(), play);
            }
        }
    }
}

/// Own the temporal spread of a [`FireworksRequest`]: callers say "fireworks
/// here" and this system fans it into a short, spatially distributed sequence of
/// explosion VFX/SFX over the request's duration.
pub fn process_fireworks_requests(
    mut commands: Commands,
    mut requests: MessageReader<FireworksRequest>,
    active_session: Option<Res<ActiveSessionScope>>,
) {
    let spawn_scope = SessionSpawnScope::for_optional_active_session(active_session.as_deref());
    for request in requests.read() {
        let Some(spawn_scope) = spawn_scope else {
            continue;
        };
        let count = request.count.max(5).min(24) as usize;
        let duration = request.duration.max(0.35);
        let mut schedule = Vec::with_capacity(count);
        for i in 0..count {
            let f = if count <= 1 {
                0.0
            } else {
                i as f32 / (count - 1) as f32
            };
            let jitter_t = (((i * 17 + 11) % 9) as f32 - 4.0) * 0.018;
            let at = (0.08 + 0.84 * f) * duration + jitter_t;
            let x_jitter = ((i * 37 + 13) % 101) as f32 / 100.0 - 0.5;
            let y_jitter = ((i * 53 + 29) % 101) as f32 / 100.0;
            let wave = (f * TAU * 1.65).sin() * request.spread.x * 0.18;
            let offset = ae::Vec2::new(
                x_jitter * request.spread.x + wave,
                -request.spread.y * (0.22 + 0.78 * y_jitter),
            );
            let fx = match i % 5 {
                0 => ambition_vfx::fx::ids::STARBURST,
                1 => ambition_vfx::fx::ids::CLASSIC_BURST,
                2 => ambition_vfx::fx::ids::BURST_ROUND,
                3 => ambition_vfx::fx::ids::SHOCKWAVE,
                _ => ambition_vfx::fx::ids::SMOKE_BURST,
            };
            let scale = 0.82 + (((i * 19 + 7) % 9) as f32) * 0.055;
            schedule.push(FireworkBurstSpec {
                at: at.max(0.0),
                offset,
                fx,
                scale,
            });
        }
        schedule.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));
        commands.spawn_session_scoped(
            spawn_scope,
            (
                Name::new("Firework explosion sequence"),
                FireworkSequence {
                    room: request.room,
                    origin: request.origin,
                    age: 0.0,
                    next_index: 0,
                    schedule,
                },
            ),
        );
    }
}

pub fn tick_firework_sequences(
    mut commands: Commands,
    presentation_time: ambition_time::PresentationTime,
    mut sequences: Query<(Entity, &mut FireworkSequence)>,
    mut effects: MessageWriter<FxRequest>,
) {
    let dt = presentation_time.wall_dt().max(0.0);
    for (entity, mut sequence) in &mut sequences {
        sequence.age += dt;
        while sequence.next_index < sequence.schedule.len()
            && sequence.schedule[sequence.next_index].at <= sequence.age
        {
            let burst = sequence.schedule[sequence.next_index];
            effects.write(
                FxRequest::new(sequence.room, sequence.origin + burst.offset, burst.fx)
                    .with_scale(burst.scale),
            );
            sequence.next_index += 1;
        }
        let done = sequence.next_index >= sequence.schedule.len()
            && sequence
                .schedule
                .last()
                .map(|last| sequence.age > last.at + 0.75)
                .unwrap_or(true);
        if done {
            commands.entity(entity).despawn();
        }
    }
}

/// The set that holds [`vfx_spawn_messages`]. A system that must change the
/// effect sheets before this frame's effects are spawned orders itself before
/// this set.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VfxSpawnSet;

/// Presentation-side subscriber. Reads [`VfxInRoom`] rows and spawns particle
/// / impact / slash entities. Skipped in headless builds.
///
/// Each row is drawn in its own live room: placed by that room's geometry and
/// stamped with that room, so the room's view band draws it and the room's
/// retirement takes it (V2f). An unroomed row is drawn in the sole live room,
/// and not at all while two rooms are live.
pub fn vfx_spawn_messages(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: Commands,
    mut messages: MessageReader<VfxInRoom>,
    geometry: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    rooms: LiveRooms,
    assets: Option<Res<ambition_sprite_sheet::game_assets::GameAssets>>,
    active_session: Option<Res<ActiveSessionScope>>,
    // Speech bubbles use typographic quotes, so they need a real face.
    // `None` falls back to Bevy's ASCII-only subset.
    ui_fonts: Option<Res<crate::ui_fonts::UiFonts>>,
    // Each heart style is drawn once on first use. Without an image store
    // (a headless test) the particles retain their fallback colour.
    mut images: Option<ResMut<Assets<Image>>>,
    mut heart_images: Local<std::collections::HashMap<HeartStyle, Handle<Image>>>,
    time: Res<Time>,
    mut fault_episodes: Local<portal_fault::FaultEpisodes>,
    quality: Option<Res<ambition_persistence::settings::ResolvedVisualQuality>>,
    // Counts the bursts, so two from one spot do not throw the same rays.
    mut bursts: Local<usize>,
    particle_art: particle_art::DrawnParticles,
    mut defeat_accents: Local<std::collections::BTreeMap<(ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, i32, i32), f64>>,
) {
    let session_scope = SessionSpawnScope::for_optional_active_session(active_session.as_deref());
    let bubble_font = ui_fonts
        .as_deref()
        .map(|fonts| fonts.text_font(18.0, crate::ui_fonts::UiFontWeight::Regular))
        .unwrap_or_default();
    let bubble_quotes = ui_fonts.as_deref().is_some_and(crate::ui_fonts::UiFonts::has_dialog_font);
    let fault_font = ui_fonts
        .as_deref()
        .map(|fonts| fonts.text_font(8.0, crate::ui_fonts::UiFontWeight::Monospace))
        .unwrap_or_default();
    let now = time.elapsed_secs_f64();
    defeat_accents.retain(|_, until| *until > now);
    let dust_scale = quality.as_ref().map_or(1.0, |quality| quality.budget.particles.spawn_rate_scale);
    let mut dust_left = (48.0 * dust_scale) as usize;
    let mut defeat_left = (24.0 * dust_scale).ceil() as usize;
    for message in messages.read() {
        *bursts = bursts.wrapping_add(1) % 997;
        let Some(room) = message.room.or_else(|| rooms.sole()) else {
            continue;
        };
        let Some(world) = geometry.in_room(room) else {
            continue;
        };
        let world = &world.0;
        let spawn_scope = session_scope.map(|scope| scope.in_room(Some(room)));
        match message.vfx.clone() {
            VfxMessage::DefeatAccent { pos } => {
                let count = ((3.0 * dust_scale).ceil() as usize).min(defeat_left);
                if count == 0 {
                    continue;
                }
                let cell = (room, (pos.x / 80.0).floor() as i32, (pos.y / 80.0).floor() as i32);
                if let std::collections::btree_map::Entry::Vacant(slot) = defeat_accents.entry(cell) {
                    slot.insert(now + 0.28);
                    defeat_left -= count;
                    spawn_burst(&mut commands, spawn_scope, world, pos, count, 105.0,
                        [0.84, 0.93, 1.0, 0.62], ParticleKind::Spark, *bursts);
                }
            }
            VfxMessage::Fracture(fracture) => {
                let origin = fracture.dust_origin();
                let toward = fracture.direction();
                let color = fracture.material.dust_color();
                let stamp = Some(FractureVisual(RoomWrite { room, tick: fracture.tick }));
                let material = fracture.material;
                let (dust, chips) = if fracture.breaks_apart() {
                    (material.dust_count, material.chip_count)
                } else {
                    (material.dust_count.min(3), material.chip_count.min(2))
                };
                let dust = ((dust as f32 * dust_scale).ceil() as usize).min(dust_left);
                dust_left -= dust;
                if dust > 0 {
                    spawn_jet(&mut commands, spawn_scope, world, origin, toward,
                        1.3, dust, 105.0 * material.drive, color, ParticleKind::Dust, stamp);
                }
                let chips = ((chips as f32 * dust_scale) as usize).min(dust_left);
                dust_left -= chips;
                if chips > 0 {
                    spawn_jet(&mut commands, spawn_scope, world, origin, toward,
                        1.1, chips, 150.0 * material.drive, color, ParticleKind::Shard, stamp);
                }
            }
            VfxMessage::Burst {
                pos,
                count,
                speed,
                color,
                kind,
            } => {
                spawn_burst(
                    &mut commands,
                    spawn_scope,
                    world,
                    pos,
                    count as usize,
                    speed,
                    color,
                    kind,
                    *bursts,
                );
            }
            VfxMessage::Jet {
                pos,
                toward,
                spread,
                count,
                speed,
                color,
                kind,
            } => spawn_jet(
                &mut commands,
                spawn_scope,
                world,
                pos,
                toward,
                spread,
                count as usize,
                speed,
                color,
                kind,
                None,
            ),
            VfxMessage::Beam {
                pos,
                toward,
                length,
                width,
                color,
                seconds,
            } => spawn_beam(&mut commands, spawn_scope, world, pos, toward, length, width, color, seconds),
            VfxMessage::Dust { pos, facing } => {
                // The authored puff where the sheet has one; the procedural
                // dots where it does not (a composition without the FX sheet).
                if particle_art.look().is_some() {
                    spawn_ground_dust(&mut commands, spawn_scope, world, pos, &[-1.0, 1.0], 1.0, *bursts);
                } else if resolve_drawable(&sprite_content, assets.as_deref(), LANDING_PUFF_FX).is_some() {
                    spawn_effect(
                        &sprite_content,
                        &mut commands,
                        spawn_scope,
                        world,
                        assets.as_deref(),
                        pos,
                        LANDING_PUFF_FX,
                        LANDING_PUFF_FX_SCALE,
                        ambition_vfx::FxPose { mirror: facing < 0.0, angle: 0.0 },
                    );
                } else {
                    spawn_dust(&mut commands, spawn_scope, world, pos, facing)
                }
            }
            VfxMessage::Impact { pos, blow } => {
                spawn_hit_marker(&sprite_content, &mut commands, spawn_scope, world, assets.as_deref(), pos, blow)
            }
            VfxMessage::GroundRings { shape, pos, width, count, seconds, color } => {
                light::spawn_ground_rings(&mut commands, spawn_scope, world, pos, shape, width, count, seconds, color)
            }
            VfxMessage::KickFlash { pos, reach, color } => {
                light::spawn_kick_flash(&mut commands, spawn_scope, world, pos, reach, color, *bursts)
            }
            VfxMessage::CoinPop { pos } => spawn_coin_pop(&mut commands, spawn_scope, world, pos),
            VfxMessage::Hearts { pos, count, style } => {
                let image = images.as_deref_mut().map(|images| {
                    heart_images.entry(style).or_insert_with(|| images.add(heart_sprite_image(style))).clone()
                });
                spawn_hearts(&mut commands, spawn_scope, world, image, pos, count as usize, style)
            }
            // The painted skid is a few pixels tall at this size, where it reads
            // as a slab. A move that asks for a big one gets the painting.
            VfxMessage::Effect { pos, fx, pose, scale }
                if fx == SKID_PUFF_FX && scale <= 1.5 * SKID_PUFF_FX_SCALE && particle_art.look().is_some() =>
            {
                let side = if pose.mirror { 1.0 } else { -1.0 };
                spawn_ground_dust(&mut commands, spawn_scope, world, pos, &[side], scale / SKID_PUFF_FX_SCALE, *bursts);
            }
            VfxMessage::Effect {
                pos,
                fx,
                scale,
                pose,
            } => {
                spawn_effect(&sprite_content,
                    &mut commands,
                    spawn_scope,
                    world,
                    assets.as_deref(),
                    pos,
                    fx,
                    scale,
                    pose,
                );
            }
            VfxMessage::EffectOn {
                owner,
                pos,
                fx,
                scale,
                pose,
            } => {
                if let Some(effect) = spawn_effect(&sprite_content,
                    &mut commands,
                    spawn_scope,
                    world,
                    assets.as_deref(),
                    pos,
                    fx,
                    scale,
                    pose,
                ) {
                    commands.entity(effect).insert(RidesBody { owner, offset: None });
                }
            }
            VfxMessage::BlinkEffects {
                from,
                to,
                precision,
            } => {
                spawn_blink_effects(&sprite_content, &mut commands, spawn_scope, world, assets.as_deref(), from, to, precision);
            }
            // The melee slash is drawn by
            // `rendering::slash_visuals::spawn_slash_effects`. No-op here so the
            // match stays exhaustive.
            VfxMessage::Slash { .. } => {}
            VfxMessage::ResetEffects { from, to } => {
                spawn_reset_effects(&mut commands, spawn_scope, world, from, to);
            }
            VfxMessage::PortalFault { pos, normal, half_length, glyph, episode } => {
                if fault_episodes.starts(episode, time.elapsed_secs()) {
                    portal_fault::spawn_portal_fault(
                        &mut commands,
                        spawn_scope,
                        world,
                        &fault_font,
                        pos,
                        normal,
                        half_length,
                        glyph,
                        episode,
                    );
                }
            }
            // Drawn across the screen by the HUD (`hud::show_view_captions`).
            VfxMessage::Caption { .. } => {}
            VfxMessage::SpeechBubble { speaker, pos, text } => {
                spawn_speech_bubble(&mut commands, spawn_scope, world, speaker, pos, &text, &bubble_font, bubble_quotes);
            }
            // Drawn by `rendering::actors::animation::start_bark_poses`.
            VfxMessage::BarkGesture { .. } => {}
            // Drawn by `rendering::actors::rigged::start_body_dissolves`.
            VfxMessage::BodyDissolve { .. } => {}
            // Drawn by `lines::receive_decorations`, which keeps each lease
            // as one effect.
            VfxMessage::Lightning { .. } | VfxMessage::LightningAura { .. } => {}
        }
    }
}

/// Can `fx` be drawn as art now, and from what?
///
/// Resolve a named effect. `None` means the row or its sheet is unavailable.
pub fn resolve_drawable<'a>(sprite_content: &'a ambition_sprite_sheet::SpriteContent,
    assets: Option<&'a ambition_sprite_sheet::game_assets::GameAssets>,
    fx: FxId,
) -> Option<(
    &'a AuthoredEffect,
    &'a ambition_sprite_sheet::character::CharacterSpriteAsset,
    usize,
)> {
    let effect = authored_effect_for(&sprite_content, fx)?;
    let asset = assets?.fx.get(effect.sheet)?;
    let slot = asset.spec.clip_slot([effect.name])?;
    Some((effect, asset, slot))
}

/// How big an unscaled authored effect is drawn, in world units.
///
/// This is the default. A move can author `Vfx { scale }` (see
/// `MoveEventKind::Vfx`). The value is a little under a fighter's height, so
/// the effect reads as the body's own burst.
pub const FX_DEFAULT_WORLD_SIZE: f32 = 56.0;

/// Draw the authored effect `fx`, or fall back.
///
/// Three outcomes: the id names no shipped row (a counted miss: wrong id or
/// missing art); the row's sheet is not decoded (`--no-assets`, or FX
/// manifests not baked); or it draws.
fn spawn_effect(sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    assets: Option<&ambition_sprite_sheet::game_assets::GameAssets>,
    pos: ae::Vec2,
    fx: FxId,
    scale: f32,
    pose: ambition_vfx::FxPose,
) -> Option<Entity> {
    let session_scope = session_scope?;
    if authored_effect_for(&sprite_content, fx).is_none() {
        note_effect_miss(&sprite_content, fx);
    }
    // An unavailable effect must not draw a different effect.
    let (effect, asset, slot) = resolve_drawable(&sprite_content, assets, fx)?;
    Some(draw_effect_clip(
        commands,
        session_scope,
        world,
        pos,
        effect,
        asset,
        slot,
        scale,
        pose,
    ))
}

/// The generic hit marker: what an ordinary impact looks like.
///
/// Uses the engine's `generic_action_fx` sheet, which has `hit_soft`,
/// `hit_hard`, `hit_metal`, and `hit_energy`.
///
/// `hit_soft` for every impact. [`ambition_vfx:ImpactMaterial`] tells flesh,
/// robot, and metal apart, but the material is on the victim's `HurtFeedback`
/// and `VfxMessage:Impact` has only a position. Joining them needs a message
/// change and a design decision.
pub const GENERIC_HIT_FX: FxId = FxId::from_static("hit_soft");

/// How big a generic hit draws, as a multiple of [`FX_DEFAULT_WORLD_SIZE`].
///
/// Measured, not derived. The sheet's `body_pixel_bbox` (48 of a 128px frame)
/// describes only the opening frame; later frames fill the square, so the drawn
/// size is the frame size. At `0.6` the spark is about 34 units, two-thirds of
/// a 46-unit fighter: clear at the contact point, but not the focus.
const GENERIC_HIT_FX_SCALE: f32 = 0.6;

/// Draw the shipped hit art at `pos`, or fall back to the bare marker.
///
/// A composition with no decoded sheets draws the procedural hit marker.
fn spawn_hit_marker(sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    assets: Option<&ambition_sprite_sheet::game_assets::GameAssets>,
    pos: ae::Vec2,
    blow: ambition_vfx::ImpactBlow,
) {
    let Some(scope) = session_scope else {
        return;
    };
    let Some((effect, asset, slot)) = resolve_drawable(&sprite_content, assets, hit_marker_row(blow)) else {
        spawn_impact(commands, Some(scope), world, pos);
        return;
    };
    draw_effect_clip(
        commands,
        scope,
        world,
        pos,
        effect,
        asset,
        slot,
        hit_marker_scale(blow),
        hit_marker_pose(blow),
    );
}

/// Which authored row a connect draws: the victim's material picks the
/// family, the room's light/heavy line picks the tier.
fn hit_marker_row(blow: ambition_vfx::ImpactBlow) -> FxId {
    match (blow.material, blow.heavy) {
        (ambition_vfx::ImpactMaterial::Metal | ambition_vfx::ImpactMaterial::Robot, _) => HIT_METAL_FX,
        (_, true) => HIT_HARD_FX,
        (_, false) => GENERIC_HIT_FX,
    }
}

/// How big a connect draws: a hit on the heavy line at 1.4x the generic size,
/// a jab at a quarter of the line at 0.8x, a charged smash past it bigger,
/// clamped so a 1-damage poke still marks and a charge does not fill the view.
fn hit_marker_scale(blow: ambition_vfx::ImpactBlow) -> f32 {
    GENERIC_HIT_FX_SCALE * (HIT_SCALE_FLOOR + HIT_SCALE_PER_STRENGTH * blow.strength.max(0.0)).clamp(0.6, 2.2)
}

/// The spark turned along the launch, so a spike's mark points down and a
/// kill blow's points off the stage; upright where nothing was thrown.
fn hit_marker_pose(blow: ambition_vfx::ImpactBlow) -> ambition_vfx::FxPose {
    match blow.launch {
        Some(launch) if launch.length_squared() > 1e-6 => ambition_vfx::FxPose {
            mirror: false,
            angle: screen_angle(launch),
        },
        _ => ambition_vfx::FxPose::UPRIGHT,
    }
}

/// The authored touchdown puff (`generic_action_fx`), drawn at the feet for
/// every `Dust` request: a landing, a jump, a roll.
pub(crate) const LANDING_PUFF_FX: FxId = FxId::from_static("landing_puff");
/// The authored skid (`generic_action_fx`), for a dash start and a turnaround.
pub(crate) const SKID_PUFF_FX: FxId = FxId::from_static("skid_puff");
/// A puff is low and wide; at 0.45 it is about a body width across.
pub(crate) const LANDING_PUFF_FX_SCALE: f32 = 0.45;
pub(crate) const SKID_PUFF_FX_SCALE: f32 = 0.4;
const HIT_HARD_FX: FxId = FxId::from_static("hit_hard");
const HIT_METAL_FX: FxId = FxId::from_static("hit_metal");
const HIT_SCALE_FLOOR: f32 = 0.6;
const HIT_SCALE_PER_STRENGTH: f32 = 0.8;

/// Spawn one resolved effect clip. Shared by [`spawn_effect`] and
/// [`spawn_hit_marker`] so both size, pose, animate, and scope effects the
/// same way.
#[allow(clippy::too_many_arguments)]
fn draw_effect_clip(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    pos: ae::Vec2,
    effect: &AuthoredEffect,
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
    slot: usize,
    scale: f32,
    pose: ambition_vfx::FxPose,
) -> Entity {
    let scale = scale.max(0.1);
    let render_size = BVec2::splat(FX_DEFAULT_WORLD_SIZE * scale);
    // Not `build_character_sprite_with_render_size`: that opens on
    // `CharacterAnim::Idle`, and an effect sheet has no idle row, so it
    // panics. The clip's first frame is the correct opening frame.
    let mut sprite = Sprite::from_atlas_image(
        asset.texture.clone(),
        bevy::image::TextureAtlas {
            layout: asset.layout.clone(),
            index: asset.spec.flat_index_at(slot, 0),
        },
    );
    sprite.custom_size = Some(render_size);
    // `FxPose:UPRIGHT` is the identity, so emitters with no pose draw as
    // before.
    sprite.flip_x = pose.mirror;
    let mut animator = CharacterAnimator::new(asset);
    animator.request_clip(
        [effect.name],
        ambition_sprite_sheet::character::CharacterAnim::Idle,
    );
    // A packed sheet trims each frame to its own rect. The quad above is the
    // LOGICAL frame; each drawn frame takes its own size and place inside it
    // (`trimmed_frame`), or a frame trimmed to an 8 px dot is stretched over
    // the whole effect as a solid square.
    animator.ensure_render_basis(render_size, BVec2::ZERO);
    let mut anchor = bevy::sprite::Anchor::CENTER;
    trimmed_frame(&mut sprite, &mut anchor, &animator, pose.mirror);
    commands.spawn_session_scoped(
        session_scope,
        (
            Name::new(format!("VFX effect: {}", effect.name)),
            PreparedSpriteFrame { raster: sprite, anchor }.with_plane(),
            Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX + 6.0))
                .with_rotation(Quat::from_rotation_z(pose.angle)),
            animator,
            EffectVisual {
                pos,
                age: 0.0,
                // The authored clip length.
                duration: effect.clip_secs().max(0.05),
                fade: effect.fade,
            },
        ),
    )
    .id()
}

impl SpeechBubbleVisual {
    fn new(speaker: Option<Entity>, pos: ae::Vec2, duration: f32) -> Self {
        Self {
            pos,
            speaker,
            age: 0.0,
            duration,
        }
    }
}

fn speech_bubble_progress(age: f32, duration: f32) -> f32 {
    if duration <= 0.0 {
        return 1.0;
    }
    (age / duration).clamp(0.0, 1.0)
}

/// The slow float every line does while it fades, at most 14. Applied to the
/// anchor; the placement pass adds any further lift the frame needs.
fn speech_bubble_rise(age: f32, duration: f32) -> f32 {
    SPEECH_BUBBLE_BASE_RISE * speech_bubble_progress(age, duration)
}

fn speech_bubble_alpha(age: f32, duration: f32) -> f32 {
    let t = speech_bubble_progress(age, duration);
    let alpha = if t < 0.75 {
        1.0
    } else {
        1.0 - (t - 0.75) / 0.25
    };
    alpha.clamp(0.0, 1.0)
}

/// Publish where the line wants to be and how visible it wants to be.
///
/// It writes neither `Transform` nor `TextColor`. The placement pass is the
/// only writer of both for every [`WorldLabel`]. With two writers, a pass that
/// reads back its own last transform accumulates its correction and drifts.
fn publish_speech_bubble_label(
    world: &ae::World,
    bubble: &SpeechBubbleVisual,
    label: &mut crate::rendering::label_layout::WorldLabel,
) {
    let rise = speech_bubble_rise(bubble.age, bubble.duration);
    label.anchor = world_to_bevy(
        world,
        bubble.pos + ae::Vec2::new(0.0, -rise),
        WORLD_Z_FX + 8.0,
    );
    label.owner_opacity = speech_bubble_alpha(bubble.age, bubble.duration);
}

pub fn update_speech_bubbles(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    owners: Query<&ambition_sim_view::presented_pose::PresentedPose>,
    mounts: ambition_sim_view::TallMounts,
    mut query: Query<(
        Entity,
        &mut SpeechBubbleVisual,
        &mut crate::rendering::label_layout::WorldLabel,
        Option<&mut RidesBody>,
    )>,
) {
    let dt = time.delta_secs();
    // The youngest line of each speaker: a body says one thing at a time.
    let mut newest = std::collections::HashMap::<Entity, (f32, Entity)>::new();
    for (entity, bubble, ..) in &query {
        if let Some(speaker) = bubble.speaker {
            let line = newest.entry(speaker).or_insert((bubble.age, entity));
            if bubble.age < line.0 {
                *line = (bubble.age, entity);
            }
        }
    }
    for (entity, mut bubble, mut label, rides) in &mut query {
        bubble.age += dt;
        let replaced = bubble.speaker.is_some_and(|speaker| newest[&speaker].1 != entity);
        if replaced || bubble.age >= bubble.duration {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some(mut rides) = rides {
            if let Ok(body) = owners.get(rides.owner) {
                let at = body.presented();
                let offset = *rides.offset.get_or_insert(bubble.pos - at);
                bubble.pos = at + offset;
            }
        }
        // Each bubble is placed by its own live room.
        if let Some(world) = world.of(entity) {
            publish_speech_bubble_label(&world.0, &bubble, &mut label);
            // The side is taken once: a speaker that crosses the middle of the
            // room does not throw the line over to the other side.
            if label.aside == 0.0 {
                if let Some(body) = bubble.speaker.and_then(|speaker| owners.get(speaker).ok()) {
                    let outward = bubble.speaker.and_then(|speaker| mounts.side_of(speaker));
                    label.beside = outward.is_some();
                    let side = outward.unwrap_or(if bubble.pos.x > world.0.size.x * 0.5 { -1.0 } else { 1.0 });
                    label.aside = side * body.size().x * 0.5;
                }
            }
        }
    }
}

/// Size and place `sprite` for the animator's current frame: a trimmed frame
/// draws its own rect where it sits in the logical frame. An untrimmed sheet
/// keeps the quad it was given.
fn trimmed_frame(
    sprite: &mut Sprite,
    anchor: &mut bevy::sprite::Anchor,
    animator: &CharacterAnimator,
    mirror: bool,
) {
    if let Some((size, mut at)) = animator.current_render() {
        sprite.custom_size = Some(size);
        if mirror {
            at.x = -at.x;
        }
        anchor.0 = at;
    }
}

fn update_effects(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    owners: Query<&ambition_sim_view::presented_pose::PresentedPose>,
    mut query: Query<(
        Entity,
        &mut EffectVisual,
        &mut Transform,
        &mut PreparedSpriteFrame,
        Option<&mut Sprite>,
        &mut CharacterAnimator,
        Option<&mut bevy::sprite::Anchor>,
        Option<&mut RidesBody>,
    )>,
) {
    let dt = time.delta_secs();
    for (entity, mut fx, mut transform, mut art, plane, mut animator, plane_anchor, rides) in &mut query {
        // A ridden effect keeps its offset from where its body is drawn; a
        // body that is gone leaves it where it last was.
        if let Some(mut rides) = rides {
            if let Ok(body) = owners.get(rides.owner) {
                let at = body.presented();
                let offset = *rides.offset.get_or_insert(fx.pos - at);
                fx.pos = at + offset;
            }
        }
        fx.age += dt;
        if fx.age >= fx.duration {
            commands.entity(entity).despawn();
            continue;
        }
        let index = animator.tick(dt);
        let frame = &mut *art;
        if let Some(atlas) = frame.raster.texture_atlas.as_mut() {
            atlas.index = index;
        }
        let mirror = frame.raster.flip_x;
        trimmed_frame(&mut frame.raster, &mut frame.anchor, &animator, mirror);
        let t = (fx.age / fx.duration).clamp(0.0, 1.0);
        let alpha = match fx.fade {
            ambition_sprite_sheet::fx::FxFade::OverItsLife => 1.0 - t,
            ambition_sprite_sheet::fx::FxFade::InItsFrames => 1.0,
        };
        if let Some(world) = world.of(entity) {
            transform.translation = world_to_bevy(&world.0, fx.pos, WORLD_Z_FX + 6.0);
        }
        frame.raster.color = Color::srgba(1.0, 1.0, 1.0, alpha);
        PreparedSpriteFrame::bind_changes(&art, plane, plane_anchor);
    }
}

pub fn update_particles(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    gravity: ambition_platformer2d_shared_tangle::gravity::GravityCtx,
    pace: ambition_platformer2d_shared_tangle::lifecycle::RoomFreeze,
    particle_art: particle_art::DrawnParticles,
    mut query: Query<(Entity, &mut ParticleVisual, &mut Transform, WorldSpriteRaster, Option<&FractureVisual>)>,
) {
    let drawn_art = particle_art.look();
    for (entity, mut p, mut transform, mut art, fracture) in &mut query {
        let dt = time.delta_secs() * fracture.map_or(1.0, |_| pace.scale_of(entity));
        // Drawn smoke hangs and tears; a square has nothing to show for it.
        let hangs = drawn_art.is_some() && p.kind == ParticleKind::Smoke;
        p.age += if hangs { dt / particle_art::SMOKE_LINGERS } else { dt };
        if p.age >= p.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let down = fracture.map_or(BVec2::Y, |stamp| gravity.dir_at(Some(stamp.0.room), p.pos));
        // Drawn smoke floats; under a square's weight it sinks into the floor.
        let acceleration = down * if hangs { 0.0 } else { p.gravity * dt };
        p.vel += acceleration;
        let drag = (1.0 - p.drag * dt).clamp(0.0, 1.0);
        p.vel *= drag;
        let velocity = p.vel;
        p.pos += velocity * dt;
        if let Some((drawn, detail)) = drawn_art.filter(|_| particle_art::covers(p.kind)) {
            let seed = entity.to_bits() as u32;
            let look = particle_art::dress(&p, seed, screen_angle(p.vel), detail);
            if let Some(world) = world.of(entity) {
                transform.translation = world_to_bevy(&world.0, p.pos, WORLD_Z_FX)
                    + particle_art::curl(&p, seed).extend(0.0);
            }
            transform.rotation = bevy::math::Quat::from_rotation_z(look.turn);
            drawn.draw(&mut art, look.cell, look.size, look.color);
            continue;
        }
        let t = (p.age / p.lifetime).clamp(0.0, 1.0);
        let alpha = p.rgba[3] * (1.0 - t);
        let size = match p.kind {
            ParticleKind::Spark => p.radius * (1.0 - 0.35 * t),
            ParticleKind::Dust | ParticleKind::Smoke => p.radius * (1.0 + 0.70 * t),
            ParticleKind::Shard | ParticleKind::Coin => p.radius * (1.0 - 0.15 * t),
            // Swells in, then holds its size as it fades.
            ParticleKind::Heart => p.radius * (0.6 + 0.4 * (t * 5.0).min(1.0)),
            ParticleKind::Streak => p.radius * (1.0 - 0.5 * t),
        };
        if let Some(world) = world.of(entity) {
            transform.translation = world_to_bevy(&world.0, p.pos, WORLD_Z_FX);
        }
        let extent = if p.kind == ParticleKind::Streak {
            // Stretched along its velocity: the faster, the longer.
            let length = (p.vel.length() * STREAK_SECONDS).max(size * 2.0);
            transform.rotation = bevy::math::Quat::from_rotation_z(screen_angle(p.vel));
            BVec2::new(length, size.max(0.5))
        } else {
            BVec2::splat(size.max(0.5))
        };
        art.set_size_and_color(extent, rgba(p.rgba[0], p.rgba[1], p.rgba[2], alpha));
    }
}

/// How long a streak's drawn line is, as the seconds of travel at its speed.
const STREAK_SECONDS: f32 = 0.045;

/// The angle on screen of a world-space direction (world +y is down, Bevy +y
/// is up), for a sprite whose length lies along its +x axis.
fn screen_angle(world_dir: ae::Vec2) -> f32 {
    (-world_dir.y).atan2(world_dir.x)
}

/// A column of light from `base` along `toward`. See [`VfxMessage::Beam`].
#[derive(Component)]
#[require(AnimatedWorldSpriteTint)]
pub struct BeamVisual {
    base: ae::Vec2,
    toward: ae::Vec2,
    length: f32,
    width: f32,
    rgba: [f32; 4],
    age: f32,
    lifetime: f32,
}

/// The fraction of its lifetime a beam takes to reach its full length.
const BEAM_GROWTH: f32 = 0.18;

/// The beam's drawn length and width at age fraction `t` in `0..=1`: it
/// shoots out quickly (ease-out), then holds its length while it thins.
fn beam_shape(length: f32, width: f32, t: f32) -> (f32, f32) {
    let grown = (t / BEAM_GROWTH).min(1.0);
    let reach = 1.0 - (1.0 - grown) * (1.0 - grown);
    (length * reach, width * (1.0 - 0.7 * t))
}

pub fn spawn_beam(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    base: ae::Vec2,
    toward: ae::Vec2,
    length: f32,
    width: f32,
    color_rgba: [f32; 4],
    seconds: f32,
) {
    let Some(session_scope) = session_scope else {
        return;
    };
    let toward = toward.normalize_or(ae::Vec2::new(0.0, -1.0));
    commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame::colored(
                rgba(color_rgba[0], color_rgba[1], color_rgba[2], color_rgba[3]),
                BVec2::new(1.0, width),
            ).with_plane(),
            Transform::from_translation(world_to_bevy(world, base, WORLD_Z_FX + 1.0))
                .with_rotation(bevy::math::Quat::from_rotation_z(screen_angle(toward))),
            BeamVisual {
                base,
                toward,
                length,
                width,
                rgba: color_rgba,
                age: 0.0,
                lifetime: seconds.max(0.05),
            },
        ),
    );
}

pub fn update_beams(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    particle_art: particle_art::DrawnParticles,
    mut query: Query<(Entity, &mut BeamVisual, &mut Transform, WorldSpriteRaster)>,
) {
    let drawn_art = particle_art.look();
    let dt = time.delta_secs();
    for (entity, mut beam, mut transform, mut art) in &mut query {
        beam.age += dt;
        if beam.age >= beam.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (beam.age / beam.lifetime).clamp(0.0, 1.0);
        let (length, width) = beam_shape(beam.length, beam.width, t);
        // The sprite is centred on its middle, so the middle is half the drawn
        // length out from the base.
        let middle = beam.base + beam.toward * (length / 2.0);
        if let Some(world) = world.of(entity) {
            transform.translation = world_to_bevy(&world.0, middle, WORLD_Z_FX + 1.0);
        }
        if let Some((drawn, _)) = drawn_art {
            // The art thins and tears by itself, so the quad only fades late.
            let color = rgba(beam.rgba[0], beam.rgba[1], beam.rgba[2], beam.rgba[3].max(0.85) * (1.0 - t.powi(3)));
            drawn.draw_blast(&mut art, t, BVec2::new(length.max(0.5), beam.width * 1.9 * (0.8 + 0.35 * t)), color);
            continue;
        }
        let alpha = beam.rgba[3] * (1.0 - t) * (1.0 - t);
        art.set_size_and_color(
            BVec2::new(length.max(0.5), width.max(0.5)),
            rgba(beam.rgba[0], beam.rgba[1], beam.rgba[2], alpha),
        );
    }
}

pub fn update_impacts(
    mut commands: Commands,
    time: Res<Time>,
    world: LiveRoomOf<ambition_platformer2d_core::RoomGeometry>,
    particle_art: particle_art::DrawnParticles,
    mut query: Query<(Entity, &mut ImpactVisual, &mut Transform, WorldSpriteRaster)>,
) {
    let drawn_art = particle_art.look();
    let dt = time.delta_secs();
    for (entity, mut fx, mut transform, mut art) in &mut query {
        fx.age += dt;
        if fx.age >= fx.duration {
            commands.entity(entity).despawn();
            continue;
        }
        let t = (fx.age / fx.duration).clamp(0.0, 1.0);
        let radius = fx.radius + 46.0 * t;
        let alpha = 0.82 * (1.0 - t);
        if let Some(world) = world.of(entity) {
            transform.translation = world_to_bevy(&world.0, fx.pos, WORLD_Z_FX + 1.0);
        }
        if let Some((drawn, _)) = drawn_art {
            // Bursts open and slows, as the blow it stands for does.
            let opened = fx.radius + 46.0 * (1.0 - (1.0 - t).powi(3));
            drawn.draw(&mut art, particle_art::FLASH, BVec2::splat(opened * 1.3), Color::srgba(1.0, 0.95, 0.70, alpha));
            continue;
        }
        art.set_size_and_color(BVec2::splat(radius), Color::srgba(1.0, 1.0, 0.35, alpha));
    }
}

/// How wide a bark may be, in world units.
const SPEECH_BUBBLE_MAX_WIDTH: f32 = 120.0;

pub fn spawn_speech_bubble(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    speaker: Option<Entity>,
    // The speaker's head, in world space. The placement pass decides where
    // the line is drawn, on its next pass.
    pos: ae::Vec2,
    text: &str,
    // The bubble's font. Passed in, not patched a frame later like
    // `label_layout` does, because a bubble lives about a second and one
    // frame in the wrong font is noticeable.
    font: &TextFont,
    // Whether `font` is the dialogue face. Bevy's fallback,
    // `FiraMono-subset.ttf`, has no typographic quotes and draws them as
    // boxes, so without the face the line takes ASCII ones, as the menu's
    // selector does (`UiFonts::selected_marker`).
    typographic_quotes: bool,
) {
    let bubble_text = if typographic_quotes {
        format!("\u{201c}{text}\u{201d}")
    } else {
        format!("\"{text}\"")
    };
    let Some(session_scope) = session_scope else {
        return;
    };
    use crate::rendering::label_layout::{WorldLabel, WorldLabelFamily, WorldLabelStyle};

    let visual = SpeechBubbleVisual::new(speaker, pos, SPEECH_BUBBLE_DURATION);
    let text_color = Color::srgba(1.0, 1.0, 1.0, SPEECH_BUBBLE_TEXT_ALPHA);
    let outline_color = Color::srgba(0.0, 0.0, 0.0, SPEECH_BUBBLE_OUTLINE_ALPHA);
    let mut bubble = commands.spawn_session_scoped(
        session_scope,
        (
            Text2d::new(bubble_text),
            TextFont {
                font_size: FontSize::Px(18.0),
                ..font.clone()
            },
            // Width only. `TextBounds` truncates characters outside the bounds
            // after wrapping, so a height bound would cut off a long bark.
            TextBounds {
                width: Some(SPEECH_BUBBLE_MAX_WIDTH),
                height: None,
            },
            // Wrapped lines centre under each other, so the bubble stays a block
            // over its speaker.
            TextLayout::justify(Justify::Center),
            TextColor(text_color),
            Name::new(format!("Speech bubble: {text}")),
        ),
    );
    // Two speakers can say the same words from the same spot; only the
    // entity is unique.
    let owner_id = format!("speech:{}", bubble.id().index());
    let mut label = WorldLabel::new(owner_id, WorldLabelFamily::Speech, Vec3::ZERO)
        .with_style(WorldLabelStyle::outlined(text_color, outline_color, 1.25));
    publish_speech_bubble_label(world, &visual, &mut label);
    bubble.insert((
        Transform::from_translation(label.anchor),
        Visibility::Visible,
        // A line is there to be read: a portal's window does not repeat it.
        crate::platformer_presentation::main_view_layer(),
        label,
        visual,
    ));
    if let Some(owner) = speaker {
        bubble.insert(RidesBody { owner, offset: None });
    }
}

pub fn spawn_impact(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
) {
    let Some(session_scope) = session_scope else {
        return;
    };
    commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame::colored(Color::srgba(1.0, 1.0, 0.35, 0.82), BVec2::splat(12.0)).with_plane(),
            Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX + 1.0)),
            ImpactVisual {
                pos,
                age: 0.0,
                duration: 0.24,
                radius: 12.0,
            },
        ),
    );
}

pub fn spawn_reset_effects(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    from: ae::Vec2,
    to: ae::Vec2,
) {
    // Reset is a teleport-like state transition.
    if (from - to).length() > 8.0 {
        spawn_burst(
            commands,
            session_scope,
            world,
            from,
            10,
            180.0,
            [0.32, 0.48, 0.70, 0.52],
            ParticleKind::Dust,
            0,
        );
    }
    spawn_burst(
        commands,
        session_scope,
        world,
        to,
        24,
        280.0,
        [0.55, 0.85, 1.0, 0.90],
        ParticleKind::Spark,
        0,
    );
    spawn_impact(commands, session_scope, world, to);
}

/// The shortest a burst particle lives, and how much longer the longest-lived
/// one gets. `spawn_burst` spreads every particle across this window.
const BURST_MIN_LIFETIME: f32 = 0.22;
const BURST_LIFETIME_SPREAD: f32 = 0.16;

/// Velocity damping per second, by particle flavour.
const fn particle_drag(kind: ParticleKind) -> f32 {
    match kind {
        ParticleKind::Spark => 3.4,
        ParticleKind::Dust | ParticleKind::Smoke => 4.7,
        ParticleKind::Shard => 1.8,
        // A coin arcs; it does not drift to a halt in the air.
        ParticleKind::Coin => 0.0,
        ParticleKind::Heart => 0.9,
        ParticleKind::Streak => 2.6,
    }
}

/// Downward acceleration, by particle flavour.
const fn particle_gravity(kind: ParticleKind) -> f32 {
    match kind {
        ParticleKind::Spark => 300.0,
        ParticleKind::Dust | ParticleKind::Smoke => 120.0,
        ParticleKind::Shard => 650.0,
        ParticleKind::Coin => 900.0,
        // Negative: a heart keeps rising (world y is down-positive).
        ParticleKind::Heart => -30.0,
        // A streak is a line of light: it does not fall.
        ParticleKind::Streak => 0.0,
    }
}

/// How far the furthest particle of a burst travels, in world units.
///
/// [`update_particles`] damps velocity by [`particle_drag`] every frame, which
/// integrates to `v0/drag * (1 - e^(-drag * t))`; the furthest particle leaves
/// at the full `speed` and lives [`BURST_MIN_LIFETIME`] +
/// [`BURST_LIFETIME_SPREAD`].
///
/// Public because a caller that keeps a burst on screen needs its envelope,
/// not its centre. A copy of this formula elsewhere would drift when a drag
/// constant changes.
pub fn burst_reach(speed: f32, kind: ParticleKind) -> f32 {
    let drag = particle_drag(kind);
    let lifetime = BURST_MIN_LIFETIME + BURST_LIFETIME_SPREAD;
    speed / drag * (1.0 - (-drag * lifetime).exp())
}

pub fn spawn_burst(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
    count: usize,
    speed: f32,
    color_rgba: [f32; 4],
    kind: ParticleKind,
    // Turns the ring and reshuffles its speeds: a burst a tick is otherwise a
    // set of dotted rails.
    salt: usize,
) {
    let Some(session_scope) = session_scope else {
        return;
    };
    // TODO(quality): thread `ResolvedVisualQuality.budget.particles` into the
    // central VFX spawn API, then clamp `count` and spawn-rate here instead of
    // letting individual gameplay emitters interpret quality profiles.
    let count = count.max(1);
    for i in 0..count {
        let t = i as f32 / count as f32 + salt as f32 * 0.618;
        let i = i + salt * 3;
        let wobble = ((i * 37 + 17) as f32).sin() * 0.22;
        let angle = TAU * t + wobble;
        let strength = speed * (0.45 + 0.55 * ((i * 13 + 5) % 11) as f32 / 10.0);
        let vel = ae::Vec2::new(angle.cos() * strength, angle.sin() * strength);
        let radius = 2.0 + 2.5 * ((i * 5 + 1) % 7) as f32 / 6.0;
        let lifetime = BURST_MIN_LIFETIME + BURST_LIFETIME_SPREAD * ((i * 7 + 3) % 9) as f32 / 8.0;
        commands.spawn_session_scoped(
            session_scope,
            (
                PreparedSpriteFrame::colored(
                    rgba(color_rgba[0], color_rgba[1], color_rgba[2], color_rgba[3]),
                    BVec2::splat(radius),
                ).with_plane(),
                Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                ParticleVisual {
                    kind,
                    pos,
                    vel,
                    age: 0.0,
                    lifetime,
                    radius,
                    rgba: color_rgba,
                    gravity: particle_gravity(kind),
                    drag: particle_drag(kind),
                },
            ),
        );
    }
}

/// A burst thrown in one direction: see [`VfxMessage::Jet`]. The particles
/// are spread evenly across the cone, with the same deterministic variety of
/// speed, size and lifetime as [`spawn_burst`].
fn spawn_jet(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
    toward: ae::Vec2,
    spread: f32,
    count: usize,
    speed: f32,
    color_rgba: [f32; 4],
    kind: ParticleKind,
    fracture: Option<FractureVisual>,
) {
    let Some(session_scope) = session_scope else {
        return;
    };
    let toward = toward.normalize_or(ae::Vec2::new(0.0, -1.0));
    let centre = toward.y.atan2(toward.x);
    let count = count.max(1);
    for i in 0..count {
        let t = if count == 1 { 0.5 } else { i as f32 / (count - 1) as f32 };
        let wobble = ((i * 37 + 17) as f32).sin() * 0.3 * spread / count as f32;
        let angle = centre + spread * (2.0 * t - 1.0) + wobble;
        // The middle of the cone is the fastest, so the jet has a spine.
        let core = 1.0 - (2.0 * t - 1.0).abs();
        let strength = speed * (0.45 + 0.35 * core + 0.2 * ((i * 13 + 5) % 11) as f32 / 10.0);
        let vel = ae::Vec2::new(angle.cos() * strength, angle.sin() * strength);
        let radius = 2.5 + 3.0 * ((i * 5 + 1) % 7) as f32 / 6.0;
        let lifetime = BURST_MIN_LIFETIME + BURST_LIFETIME_SPREAD * ((i * 7 + 3) % 9) as f32 / 8.0;
        let mut entity = commands.spawn_session_scoped(
            session_scope,
            (
                PreparedSpriteFrame::colored(
                    rgba(color_rgba[0], color_rgba[1], color_rgba[2], color_rgba[3]),
                    BVec2::splat(radius),
                ).with_plane(),
                Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                ParticleVisual {
                    kind,
                    pos,
                    vel,
                    age: 0.0,
                    lifetime,
                    radius,
                    rgba: color_rgba,
                    gravity: particle_gravity(kind),
                    drag: particle_drag(kind),
                },
            ),
        );
        if let Some(stamp) = fracture {
            entity.insert((stamp, ambition_platformer2d_shared_tangle::lifecycle::RoomVisual));
        }
    }
}

/// One coin, up and back down: the acknowledgement for a struck coin block.
///
/// One ballistic particle, not a burst: the coin goes straight up, gravity
/// brings it back, and it is gone within a third of a second. Rise, gravity,
/// size, and colour are the tuning values; everything else follows from them.
pub fn spawn_coin_pop(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
) {
    const RISE_SPEED: f32 = 260.0;
    const FALL: f32 = particle_gravity(ParticleKind::Coin);
    const RADIUS: f32 = 5.0;
    const GOLD: [f32; 4] = [1.0, 0.84, 0.22, 1.0];

    let Some(session_scope) = session_scope else {
        return;
    };
    commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame::colored(
                rgba(GOLD[0], GOLD[1], GOLD[2], GOLD[3]),
                BVec2::splat(RADIUS * 2.0),
            ).with_plane(),
            Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
            ParticleVisual {
                kind: ParticleKind::Coin,
                pos,
                // Negative y is up: world y is down-positive.
                vel: ae::Vec2::new(0.0, -RISE_SPEED),
                age: 0.0,
                // Long enough to rise and fall back past where it started.
                lifetime: 2.0 * RISE_SPEED / FALL,
                radius: RADIUS,
                rgba: GOLD,
                gravity: FALL,
                drag: particle_drag(ParticleKind::Coin),
            },
        ),
    );
}

/// Hearts drifting up from `pos`, swaying apart as they rise.
pub fn spawn_hearts(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    image: Option<Handle<Image>>,
    pos: ae::Vec2,
    count: usize,
    style: HeartStyle,
) {
    let color = heart_color(style, image.is_some());
    const RADIUS: f32 = 11.0;
    let Some(session_scope) = session_scope else {
        return;
    };
    for i in 0..count.max(1) {
        // Spread across the count, alternating sides, the later ones slower,
        // so the hearts leave one after another rather than as one ring.
        let spread = (i as f32 + 0.5) / count.max(1) as f32 - 0.5;
        let vel = ae::Vec2::new(spread * 90.0, -(70.0 + 22.0 * ((i * 5 + 2) % 4) as f32));
        let radius = RADIUS * (0.8 + 0.25 * ((i * 3 + 1) % 3) as f32);
        let mut sprite = Sprite::from_color(rgba(color[0], color[1], color[2], color[3]), BVec2::splat(radius));
        if let Some(image) = &image {
            sprite.image = image.clone();
        }
        commands.spawn_session_scoped(
            session_scope,
            (
                PreparedSpriteFrame::centered(sprite).with_plane(),
                Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                ParticleVisual {
                    kind: ParticleKind::Heart,
                    pos: pos + ae::Vec2::new(spread * 24.0, 0.0),
                    vel,
                    age: 0.0,
                    lifetime: 1.1 + 0.15 * ((i * 7 + 3) % 4) as f32,
                    radius,
                    rgba: color,
                    gravity: particle_gravity(ParticleKind::Heart),
                    drag: particle_drag(ParticleKind::Heart),
                },
            ),
        );
    }
}

/// Organic hearts use the historical pink tint. Machine glyphs contain their
/// own high-contrast colours, so their textured sprites use a white tint.
fn heart_color(style: HeartStyle, textured: bool) -> [f32; 4] {
    match (style, textured) {
        (HeartStyle::Organic, _) => [1.0, 0.42, 0.62, 1.0],
        (HeartStyle::Circuit, false) => [0.35, 0.84, 0.70, 1.0],
        (HeartStyle::Digital, false) => [0.42, 0.80, 1.0, 1.0],
        (_, true) => [1.0; 4],
    }
}

const HEART_SIZE: u32 = 32;

// A tiny authored glyph, not a second effect system. Both are rasterized at
// 32 px and animated by the existing ParticleKind::Heart update.
// . transparent; o edge; b body; t circuit trace; n terminal; h glint.
const CIRCUIT_HEART: [&str; 16] = [
    "................",
    "................",
    "...ooo....ooo...",
    "..obbbo..obbbo..",
    ".obnnbboobbnnbo.",
    ".obbtbbbbbbtbbo.",
    ".obbttbbbbttbbo.",
    ".obbbbtbbtbbbbo.",
    "..obbbttttbbbo..",
    "...obbttttbbo...",
    "....obbttbbo....",
    ".....obnnbo.....",
    "......onno......",
    ".......oo.......",
    "................",
    "................",
];

const DIGITAL_HEART: [&str; 16] = [
    "................",
    "................",
    "..oooo....oooo..",
    "..oooo....oooo..",
    "oohhbbbbbbbbbboo",
    "oohhbbbbbbbbbboo",
    "oobbbbbbbbbbbboo",
    "oobbbbbbbbbbbboo",
    "..oobbbbbbbboo..",
    "..oobbbbbbbboo..",
    "....oobbbboo....",
    "....oobbbboo....",
    "......oooo......",
    "......oooo......",
    "................",
    "................",
];

fn machine_heart_rgba(style: HeartStyle) -> Vec<u8> {
    let rows = match style {
        HeartStyle::Circuit => &CIRCUIT_HEART,
        HeartStyle::Digital => &DIGITAL_HEART,
        HeartStyle::Organic => unreachable!("organic hearts use the implicit curve"),
    };
    let mut data = Vec::with_capacity((HEART_SIZE * HEART_SIZE * 4) as usize);
    for row in 0..HEART_SIZE as usize {
        for col in 0..HEART_SIZE as usize {
            let cell = rows[row / 2].as_bytes()[col / 2];
            let pixel = match (style, cell) {
                (_, b'.') => [0, 0, 0, 0],
                (HeartStyle::Circuit, b'o') => [39, 126, 116, 255],
                (HeartStyle::Circuit, b'b') => [83, 194, 160, 255],
                (HeartStyle::Circuit, b't') => [218, 255, 237, 255],
                (HeartStyle::Circuit, b'n') => [250, 255, 245, 255],
                (HeartStyle::Digital, b'o') => [60, 131, 189, 255],
                (HeartStyle::Digital, b'b') => [102, 202, 244, 255],
                (HeartStyle::Digital, b'h') => [214, 247, 255, 255],
                _ => unreachable!("invalid machine heart glyph cell"),
            };
            data.extend_from_slice(&pixel);
        }
    }
    data
}

/// The original antialiased implicit heart curve, unchanged.
fn organic_heart_rgba() -> Vec<u8> {
    const SIZE: u32 = HEART_SIZE;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for row in 0..SIZE {
        for col in 0..SIZE {
            // Four samples a pixel, for an antialiased edge.
            let mut inside = 0.0;
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let x = ((col as f32 + dx) / SIZE as f32 - 0.5) * 2.6;
                let y = (0.5 - (row as f32 + dy) / SIZE as f32) * 2.6 + 0.15;
                let a = x * x + y * y - 1.0;
                if a * a * a - x * x * y * y * y <= 0.0 {
                    inside += 0.25;
                }
            }
            data.extend_from_slice(&[255, 255, 255, (inside * 255.0) as u8]);
        }
    }
    data
}

fn heart_sprite_image(style: HeartStyle) -> Image {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let data = match style {
        HeartStyle::Organic => organic_heart_rgba(),
        HeartStyle::Circuit | HeartStyle::Digital => machine_heart_rgba(style),
    };
    Image::new(
        Extent3d {
            width: HEART_SIZE,
            height: HEART_SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

pub fn spawn_dust(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    pos: ae::Vec2,
    facing: f32,
) {
    let Some(session_scope) = session_scope else {
        return;
    };
    for i in 0..6 {
        let lateral = -facing * (75.0 + i as f32 * 18.0);
        let upward = -35.0 - i as f32 * 8.0;
        let radius = 3.5 + i as f32 * 0.35;
        commands.spawn_session_scoped(
            session_scope,
            (
                PreparedSpriteFrame::colored(Color::srgba(0.58, 0.62, 0.72, 0.75), BVec2::splat(radius)).with_plane(),
                Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                ParticleVisual {
                    kind: ParticleKind::Dust,
                    pos,
                    vel: ae::Vec2::new(lateral, upward),
                    age: 0.0,
                    lifetime: 0.28 + 0.03 * i as f32,
                    radius,
                    rgba: [0.58, 0.62, 0.72, 0.75],
                    gravity: 80.0,
                    drag: 4.4,
                },
            ),
        );
    }
}

/// Dust kicked up at the feet: low puffs that roll away along the ground to
/// each of `sides` (`-1` is left), the leading ones smaller and faster.
fn spawn_ground_dust(
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    feet: ae::Vec2,
    sides: &[f32],
    size: f32,
    salt: usize,
) {
    const PUFFS: usize = 3;
    const COLOR: [f32; 4] = [0.90, 0.84, 0.77, 0.72];
    let Some(session_scope) = session_scope else {
        return;
    };
    for &side in sides {
        for i in 0..PUFFS {
            let lead = i as f32 / (PUFFS - 1) as f32;
            let jitter = ((i * 5 + salt * 3) % 7) as f32 / 6.0;
            let radius = size * (3.4 - 1.3 * lead + 0.8 * jitter);
            let pos = feet + ae::Vec2::new(side * size * (2.0 + 5.0 * lead), -radius);
            commands.spawn_session_scoped(
                session_scope,
                (
                    PreparedSpriteFrame::colored(rgba(COLOR[0], COLOR[1], COLOR[2], COLOR[3]), BVec2::splat(radius))
                        .with_plane(),
                    Transform::from_translation(world_to_bevy(world, pos, WORLD_Z_FX)),
                    ParticleVisual {
                        kind: ParticleKind::Dust,
                        pos,
                        vel: ae::Vec2::new(side * (28.0 + 95.0 * lead + 18.0 * jitter), -(4.0 + 14.0 * jitter)) * size,
                        age: 0.0,
                        lifetime: 0.20 + 0.08 * jitter,
                        radius,
                        rgba: COLOR,
                        gravity: 0.0,
                        drag: particle_drag(ParticleKind::Dust),
                    },
                ),
            );
        }
    }
}

pub fn spawn_blink_effects(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    commands: &mut Commands,
    session_scope: Option<SessionSpawnScope>,
    world: &ae::World,
    assets: Option<&ambition_sprite_sheet::game_assets::GameAssets>,
    from: ae::Vec2,
    to: ae::Vec2,
    precision: bool,
) {
    for (pos, effect) in [
        (from, ambition_vfx::fx::ids::DIGITAL_DEPARTURE),
        (to, ambition_vfx::fx::ids::DIGITAL_ARRIVAL),
    ] {
        spawn_effect(
            sprite_content, commands, session_scope, world, assets, pos,
            effect,
            if precision { 1.15 } else { 1.0 },
            ambition_vfx::FxPose::default(),
        );
    }
}

/// Live ring of orbiting embers showing where the next blink will land.
///
/// This system only draws the ember ring.
#[cfg(feature = "input")]
pub fn update_blink_preview(
    mut commands: Commands,
    time: Res<Time>,
    // The ring is drawn in its blinking body's live room, by that room's
    // geometry.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    particle_art: particle_art::DrawnParticles,
    fact: Res<ambition_sim_view::BlinkPreviewFact>,
    active_session: Option<Res<ActiveSessionScope>>,
    mut existing: Query<(
        Entity,
        &BlinkPreviewVisual,
        &mut Transform,
        WorldSpriteRaster,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
    )>,
) {
    let spawn_scope = SessionSpawnScope::for_optional_active_session(active_session.as_deref());
    // Each reticle placed by its body's live room. A body whose live room
    // cannot be told shows no ring.
    let rings: Vec<_> = fact
        .reticles
        .iter()
        .map(|reticle| {
            let room = reticle.room?;
            Some((room, rooms.in_room(room)?, *reticle))
        })
        .collect();
    let Some(session_scope) = spawn_scope else {
        for (entity, ..) in &existing {
            commands.entity(entity).despawn();
        }
        return;
    };

    const RING_EMBERS: usize = 4;
    let spin = time.elapsed_secs() * 2.4;
    let pulse = 1.0 + 0.18 * (time.elapsed_secs() * 5.5).sin();
    // Match the post-blink burst palette, so the preview shows what is
    // about to happen.
    let color = |precision: bool| {
        if precision {
            rgba(0.92, 0.42, 1.00, 0.85)
        } else {
            rgba(0.42, 1.00, 0.92, 0.80)
        }
    };

    let drawn_art = particle_art.look();
    let mut drawn = vec![false; rings.len()];
    for (entity, ember, mut transform, mut art, stamp) in &mut existing {
        let Some((room, world, reticle)) = rings.get(ember.ring).copied().flatten() else {
            commands.entity(entity).despawn();
            continue;
        };
        // The body can blink into another live room while the ring shows.
        if stamp.map(|stamp| stamp.0) != Some(room) {
            commands
                .entity(entity)
                .try_insert(ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(room));
        }
        let angle = spin + ember.angle_offset;
        let offset = ae::Vec2::new(angle.cos(), angle.sin()) * reticle.body_min_extent * 0.45;
        transform.translation = world_to_bevy(&world.0, reticle.target + offset, WORLD_Z_FX + 1.5);
        let extent = BVec2::splat((reticle.body_min_extent * 0.18 * pulse).max(1.0));
        if let Some((drawn, _)) = drawn_art {
            drawn.draw(&mut art, particle_art::SPARK, extent * 2.4, particle_art::lit(color(reticle.precision)));
        } else {
            art.set_size_and_color(extent, color(reticle.precision));
        }
        drawn[ember.ring] = true;
    }

    for (ring, placed) in rings.iter().enumerate() {
        let (Some((room, world, reticle)), false) = (placed, drawn[ring]) else {
            continue;
        };
        let session_scope = session_scope.in_room(Some(*room));
        let ember_size = (reticle.body_min_extent * 0.18 * pulse).max(1.0);
        for i in 0..RING_EMBERS {
            let angle_offset = TAU * (i as f32) / RING_EMBERS as f32;
            let angle = spin + angle_offset;
            let offset = ae::Vec2::new(angle.cos(), angle.sin()) * reticle.body_min_extent * 0.45;
            commands.spawn_session_scoped(
                session_scope,
                (
                    PreparedSpriteFrame::colored(color(reticle.precision), BVec2::splat(ember_size)).with_plane(),
                    Transform::from_translation(world_to_bevy(&world.0, reticle.target + offset, WORLD_Z_FX + 1.5)),
                    BlinkPreviewVisual { ring, angle_offset },
                ),
            );
        }
    }
}

mod light;
mod particle_art;
mod portal_fault;
pub use portal_fault::PortalFaultGlyphVisual;

#[cfg(test)]
mod room_tests;
#[cfg(test)]
mod jet_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affection_glyphs_have_distinct_art_and_transparency() {
        let organic = organic_heart_rgba();
        let circuit = machine_heart_rgba(HeartStyle::Circuit);
        let digital = machine_heart_rgba(HeartStyle::Digital);
        for data in [&organic, &circuit, &digital] {
            assert_eq!(data.len(), (HEART_SIZE * HEART_SIZE * 4) as usize);
            assert_eq!(data[3], 0, "the corner is transparent");
            assert!(data.chunks_exact(4).any(|px| px[3] == 255));
        }
        assert_ne!(organic, circuit);
        assert_ne!(circuit, digital);
        assert_eq!(heart_color(HeartStyle::Organic, true), [1.0, 0.42, 0.62, 1.0]);
        assert_eq!(heart_color(HeartStyle::Circuit, true), [1.0; 4]);
        assert_eq!(heart_color(HeartStyle::Digital, true), [1.0; 4]);
    }

    /// The generic hit marker names a row that the art ships.
    ///
    /// The id is a one-way hash, so this asks the index instead of comparing
    /// strings: `authored_effect_for` answers only for a shipped name.
    #[test]
    fn the_generic_hit_marker_names_a_shipped_row() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let effect = authored_effect_for(&sprite_content, GENERIC_HIT_FX).expect(
            "`hit_soft` is not a row on any shipped FX sheet, so every impact in \
             the game draws an untextured rectangle again",
        );
        assert_eq!(effect.name, "hit_soft");
        assert_eq!(effect.sheet, "content://ambition_shared/sprites/full/generic_action_fx");
    }

    /// Every shipped effect row is addressable by its hashed name, and the sound
    /// comes with it.
    ///
    /// The index size is the number of shipped rows, not a typed number. Checking
    /// both lookups on a sample makes sure the same string finds the clip and the
    /// cue.
    #[test]
    fn an_effect_id_resolves_to_its_row_and_its_cue() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        for (name, sheet, cue) in [
            (
                "classic_burst",
                "generic_explosions",
                "vfx.explosion.classic_burst",
            ),
            (
                "sonic_boom",
                "generic_exotic_fx",
                "vfx.generic_exotic.sonic_boom",
            ),
            (
                "reductio_impact",
                "george_booul_vfx",
                "vfx.george_booul.reductio_impact",
            ),
        ] {
            let fx = FxId::new(name);
            let effect = authored_effect_for(&sprite_content, fx).unwrap_or_else(|| panic!("`{name}` ships"));
            assert_eq!(effect.sheet, format!("content://ambition_shared/sprites/full/{sheet}"));
            assert_eq!(effect_cue(&sprite_content, fx), Some(SfxId::from_static(cue)));
        }
    }

    /// The five `generic_explosions` rows resolve through the same path as every
    /// other row.
    #[test]
    fn the_five_former_enum_variants_take_the_same_path_as_every_other_row() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_vfx::fx::ids;
        for (fx, name) in [
            (ids::CLASSIC_BURST, "classic_burst"),
            (ids::BURST_ROUND, "burst_round"),
            (ids::SHOCKWAVE, "shockwave"),
            (ids::SMOKE_BURST, "smoke_burst"),
            (ids::STARBURST, "starburst"),
        ] {
            let effect = authored_effect_for(&sprite_content, fx).expect("a row of generic_explosions");
            assert_eq!(effect.name, name);
            assert_eq!(effect.sheet, "content://ambition_shared/sprites/full/generic_explosions");
        }
        // A row from another sheet, resolved by the same call.
        assert_eq!(
            authored_effect_for(&sprite_content, ids::SONIC_BOOM).map(|e| e.sheet),
            Some("content://ambition_shared/sprites/full/generic_exotic_fx"),
        );
    }

    /// An id no sheet carries resolves to nothing, not to row 0 of something.
    #[test]
    fn an_unknown_effect_resolves_to_nothing_not_to_row_zero() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        assert!(authored_effect_for(&sprite_content, FxId::new("kaboom")).is_none());
        assert!(effect_cue(&sprite_content, FxId::new("kaboom")).is_none());
    }
    /// A request's source survives the fan-out.
    ///
    /// `dispatch_move_events` scopes its `Sfx` arm by the event's presentation
    /// source, and its `Vfx` arm writes a bare `VfxMessage::Effect`. Both arms
    /// are checked: the unscoped default must stay on the plain write.
    #[test]
    fn a_requests_presentation_source_reaches_the_cue_it_pairs() {
        use ambition_sfx::{OwnedSfxMessage, PresentationSourceId};
        use bevy::prelude::*;

        fn run(source: PresentationSourceId) -> Vec<OwnedSfxMessage> {
            let mut app = App::new();
            app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
            app.add_message::<ambition_vfx::VfxInRoom>();
            app.add_message::<OwnedSfxMessage>();
            app.add_message::<FxRequest>();
            app.add_systems(Update, process_fx_requests);
            app.world_mut().write_message(
                FxRequest::new(None, ae::Vec2::ZERO, ambition_vfx::fx::ids::CLASSIC_BURST)
                    .from_source(source),
            );
            app.update();
            let messages = app.world().resource::<Messages<OwnedSfxMessage>>();
            let mut cursor = messages.get_cursor();
            cursor.read(messages).cloned().collect()
        }

        let seat = run(PresentationSourceId::from("seat_two"));
        assert_eq!(seat.len(), 1, "the paired cue did not reach the channel");
        assert_eq!(
            seat[0].source.as_str(),
            "seat_two",
            "a request attributed to a seat played as somebody else"
        );

        let anyone = run(PresentationSourceId::unscoped());
        assert_eq!(anyone.len(), 1, "the paired cue did not reach the channel");
        assert!(
            anyone[0].source.is_unscoped(),
            "the unscoped default acquired a source, so every existing caller \
             changed behaviour to buy the scoping"
        );
    }

    // Speech-bubble placement. A bubble is a `WorldLabel`, and the shared
    // ranked pass separates it from every other world label, its own family
    // included.

    use crate::rendering::label_layout::{
        label_size, LabelBox, WorldLabel, WorldLabelFamily, WorldLabelLayoutPlugin,
        WorldLabelLayoutSet, WorldLabelLayoutSettings,
    };

    fn stage() -> ambition_platformer2d_core::World {
        ambition_platformer2d_core::movement::containment::walled_box(
            ae::Vec2::new(1600.0, 900.0),
            16.0,
        )
    }

    /// The composed frame these guards read: the shared placement pass, the
    /// bubble clock and the message subscriber, wired the way
    /// `HostVfxPresentationPlugin` wires them.
    struct SpeechFrame {
        app: App,
        settings: WorldLabelLayoutSettings,
    }

    impl SpeechFrame {
        fn new() -> Self {
            use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, SessionScopeId};

            let mut app = App::new();
            app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
            app.init_resource::<Time>();
            app.add_message::<ambition_vfx::VfxInRoom>();
            app.add_plugins(WorldLabelLayoutPlugin);
            app.add_systems(
                Update,
                (vfx_spawn_messages, update_speech_bubbles)
                    .chain()
                    .before(WorldLabelLayoutSet),
            );
            app.world_mut().spawn((
                ambition_platformer2d_shared_tangle::lifecycle::activation_room_root(SessionScopeId(0)),
                ambition_platformer2d_core::RoomGeometry(stage()),
            ));
            app.world_mut().spawn((
                SessionRoot(SessionScopeId(0)),
            ));
            // The pass ranks per view, so without a view it places nothing and
            // the test would pass vacuously.
            app.world_mut().spawn((
                ambition_sim_view::LocalView,
                ambition_sim_view::LocalViewId::FIRST,
                ambition_sim_view::CameraViewState::default(),
            ));
            Self {
                app,
                settings: WorldLabelLayoutSettings::default(),
            }
        }

        fn say(&mut self, pos: ae::Vec2, text: &str) {
            self.app
                .world_mut()
                .write_message(ambition_vfx::VfxInRoom { room: None, vfx: ambition_vfx::VfxMessage::SpeechBubble {
                    speaker: None,
                    pos,
                    text: text.into(),
                } });
        }

        /// A name plate at a speaker's head, published exactly the way
        /// `sync_actor_nameplates` publishes one.
        fn plate(&mut self, name: &str, pos: ae::Vec2) {
            let anchor = world_to_bevy(&stage(), pos, WORLD_Z_FX + 8.0);
            self.app.world_mut().spawn((
                Text2d::new(name.to_string()),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_translation(anchor),
                Visibility::Visible,
                WorldLabel::new(name, WorldLabelFamily::Actor, anchor),
            ));
        }

        /// `app.update()` does not advance sim time, so advance the clock
        /// explicitly. Ageing orders the lines and moves each anchor as it
        /// floats.
        fn tick(&mut self, secs: f32) {
            self.app
                .world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs_f32(secs));
            self.app.update();
        }

        fn drawn(&mut self) -> Vec<(String, LabelBox)> {
            let settings = self.settings.clone();
            self.app
                .world_mut()
                .query_filtered::<(&Text2d, &TextFont, &Transform, &Visibility), With<WorldLabel>>()
                .iter(self.app.world())
                .filter(|(_, _, _, visibility)| **visibility != Visibility::Hidden)
                .map(|(text, font, transform, _)| {
                    (
                        text.as_str().to_string(),
                        LabelBox {
                            center: transform.translation.truncate(),
                            half: label_size(
                                None,
                                text.as_str(),
                                crate::rendering::label_layout::label_font_px(font),
                                &settings,
                            ) * 0.5,
                        },
                    )
                })
                .collect()
        }

        /// The drawn speech lines only: each opens with a quote, typographic
        /// or (without the dialogue face) ASCII.
        fn drawn_lines(&mut self) -> Vec<(String, LabelBox)> {
            self.drawn()
                .into_iter()
                .filter(|(text, _)| text.starts_with(['\u{201c}', '"']))
                .collect()
        }
    }

    /// No two drawn labels occupy the same pixels.
    #[track_caller]
    fn assert_no_overlap(drawn: &[(String, LabelBox)]) {
        for (i, (a_text, a)) in drawn.iter().enumerate() {
            for (b_text, b) in drawn.iter().skip(i + 1) {
                assert!(
                    !a.overlaps(b, 0.0),
                    "{a_text:?} and {b_text:?} were drawn through each other: \
                     {a:?} and {b:?}"
                );
            }
        }
    }

    const TAUNT: &str = "Either you are on the stage or you are not.";
    const BELAY: &str = "Belay that, ye barnacle!";

    /// Two lines from two speakers never print through each other.
    ///
    /// The pass has no per-speaker offset: it compares the boxes the lines use,
    /// in one space.
    #[test]
    fn speakers_at_different_heights_do_not_print_through_each_other() {
        let floor = |x: f32| ae::Vec2::new(x, 225.44);
        let airborne = |x: f32| ae::Vec2::new(x, 208.84);
        let higher = |x: f32| ae::Vec2::new(x, 196.62);

        let pairs = [
            [floor(150.7), airborne(180.6)],
            [airborne(180.6), floor(150.7)],
            [floor(150.7), higher(160.0)],
            [higher(160.0), floor(150.7)],
        ];
        for pair in pairs {
            let mut frame = SpeechFrame::new();
            frame.say(pair[0], TAUNT);
            frame.tick(1.0 / 60.0);
            frame.say(pair[1], BELAY);
            frame.tick(1.0 / 60.0);
            let lines = frame.drawn_lines();
            assert_eq!(lines.len(), 2, "a line went missing: {lines:?}");
            assert_no_overlap(&lines);
        }

        // George from the floor twice, then the pirate from the air; and the
        // same three as one burst, as when two CPUs taunt on the same tick.
        for burst in [false, true] {
            let mut frame = SpeechFrame::new();
            let arrivals = [
                (floor(150.7), TAUNT),
                (floor(158.3), BELAY),
                (airborne(180.6), "Arr."),
            ];
            for (pos, text) in arrivals {
                frame.say(pos, text);
                if !burst {
                    frame.tick(1.0 / 60.0);
                }
            }
            frame.tick(1.0 / 60.0);
            let lines = frame.drawn_lines();
            assert_eq!(lines.len(), 3, "a line went missing: {lines:?}");
            assert_no_overlap(&lines);
        }
    }

    /// A line already on screen and a line born this frame are placed together.
    ///
    /// The pass iterates every label that exists, so a new bubble is placed
    /// against live bubbles and other labels in one population.
    #[test]
    fn a_live_line_and_a_line_born_this_frame_are_placed_together() {
        let mut frame = SpeechFrame::new();
        frame.say(ae::Vec2::new(150.7, 225.44), TAUNT);
        frame.tick(1.0 / 60.0);
        // A beat passes, so the second line meets a live entity, not a queued
        // neighbour.
        frame.tick(0.2);
        frame.say(ae::Vec2::new(180.6, 196.62), BELAY);
        frame.tick(1.0 / 60.0);

        let lines = frame.drawn_lines();
        assert_eq!(lines.len(), 2, "both taunts should be on screen: {lines:?}");
        assert_no_overlap(&lines);
    }

    /// Four fighters all get a line, and a fifth speaker never costs legibility.
    ///
    /// A four-fighter match is the widest supported, so four lines at four
    /// heights is what the placement budget is sized for. A fifth line that the
    /// pass cannot place is hidden, never drawn over its neighbour.
    #[test]
    fn a_four_fighter_free_for_all_fits_and_a_fifth_never_prints_through() {
        // Four fighters at four assorted heights.
        let assorted = [
            (ae::Vec2::new(131.1, 225.44), TAUNT),
            (ae::Vec2::new(150.7, 208.84), BELAY),
            (ae::Vec2::new(180.6, 196.62), "Arr."),
            (ae::Vec2::new(196.0, 180.0), "Get off the stage."),
        ];
        let mut frame = SpeechFrame::new();
        for (pos, text) in assorted {
            frame.say(pos, text);
            frame.tick(1.0 / 60.0);
        }
        let lines = frame.drawn_lines();
        assert_eq!(
            lines.len(),
            4,
            "a four-fighter free-for-all lost a line: {lines:?}"
        );
        assert_no_overlap(&lines);

        // A fifth speaker: whatever fits is drawn, and nothing drawn overlaps.
        frame.say(ae::Vec2::new(210.0, 200.0), "Five of us?");
        frame.tick(1.0 / 60.0);
        let lines = frame.drawn_lines();
        assert!(
            lines.len() >= 4,
            "the fifth speaker cost more than one line: {lines:?}"
        );
        assert_no_overlap(&lines);
    }

    /// A name plate and a speech bubble at one anchor do not print through each other.
    #[test]
    fn a_name_plate_and_a_speech_bubble_do_not_print_through_each_other() {
        let speaker = ae::Vec2::new(150.7, 225.44);
        let mut frame = SpeechFrame::new();
        frame.plate("George Booul", speaker);
        frame.say(speaker, TAUNT);
        frame.tick(1.0 / 60.0);

        let drawn = frame.drawn();
        assert_eq!(
            drawn.len(),
            2,
            "the fixture must draw both the plate and the taunt: {drawn:?}"
        );
        assert_no_overlap(&drawn);
    }

    /// The plate stays and the line moves.
    ///
    /// A plate is on a body the eye tracks, so displacing it would make it hop
    /// once per taunt; a bubble already rises and is gone in two seconds.
    /// `WorldLabelFamily`'s declaration order encodes this, and this test checks
    /// it.
    #[test]
    fn the_bubble_yields_to_the_name_plate_and_not_the_other_way_round() {
        let speaker = ae::Vec2::new(150.7, 225.44);
        let plate_anchor = world_to_bevy(&stage(), speaker, WORLD_Z_FX + 8.0);

        let mut frame = SpeechFrame::new();
        frame.plate("George Booul", speaker);
        frame.say(speaker, TAUNT);
        frame.tick(1.0 / 60.0);

        let drawn = frame.drawn();
        let plate = drawn
            .iter()
            .find(|(text, _)| text == "George Booul")
            .expect("the plate must be drawn");
        assert_eq!(
            plate.1.center,
            plate_anchor.truncate(),
            "the name plate was displaced; it is the family that must NOT move"
        );
        let line = drawn
            .iter()
            .find(|(text, _)| text != "George Booul")
            .expect("the taunt must be drawn");
        assert_ne!(
            line.1.center,
            plate_anchor.truncate(),
            "the taunt stayed on its raw anchor, so nothing placed it"
        );
    }
}

/// Install the reusable FX cue pipeline: requests fan out, spawn, then age.
///
/// This function owns the three-stage order. `Platformer2dSimulationPhase`
/// and `session_world_exists` come from `ambition_platformer2d_shared_tangle`
/// (already a dependency), and `rendering::WorldLabelLayoutSet` is this
/// crate's own.
///
/// The three stages:
/// · Requests fan out into typed visual and audio messages, so they must run
///   before the subscriber (`vfx_spawn_messages`) reads them.
/// · `vfx_spawn_messages` spawns speech bubbles and the shared world-label
///   pass places them, so `.before(WorldLabelLayoutSet)` gives the sync point
///   that places a new line this frame instead of at its raw anchor.
/// · Age, integrate, and despawn last. Without them a particle never moves
///   and never leaves.
pub fn install_fx_pipeline(app: &mut bevy::prelude::App) {
    use ambition_platformer2d_shared_tangle::lifecycle::session_world_exists;
    use ambition_platformer2d_shared_tangle::schedule::Platformer2dSimulationPhase;
    use bevy::prelude::{any_with_component, IntoScheduleConfigs as _, Update};

    ambition_platformer2d_shared_tangle::lifecycle::register_room_write_retractor(
        app,
        "presentation.fracture_dust",
        |world, room, tick| {
            let mut particles = world.query_filtered::<(Entity, &FractureVisual), With<ParticleVisual>>();
            let removed: Vec<_> = particles.iter(world)
                .filter_map(|(entity, stamp)| stamp.0.retracted_by(room, tick).then_some(entity))
                .collect();
            for entity in removed {
                world.despawn(entity);
            }
        },
    );

    // Each stage runs only when it has work: a request stage when its message
    // is unread, an ageing stage while a visual of its kind exists. A room
    // with no effect in flight runs none of the ten.
    app.add_systems(
        Update,
        (
            process_fireworks_requests.run_if(ambition_platformer2d_core::a_message_waits::<FireworksRequest>),
            tick_firework_sequences.run_if(any_with_component::<FireworkSequence>),
            process_fx_requests.run_if(ambition_platformer2d_core::a_message_waits::<FxRequest>),
        )
            .chain()
            .after(Platformer2dSimulationPhase::CoreSimulation)
            .before(vfx_spawn_messages)
            .run_if(session_world_exists),
    );
    app.add_systems(
        Update,
        vfx_spawn_messages
            .in_set(VfxSpawnSet)
            .run_if(ambition_platformer2d_core::a_message_waits::<VfxInRoom>)
            .after(process_fx_requests)
            .before(crate::rendering::WorldLabelLayoutSet)
            .run_if(session_world_exists),
    );
    // The caption over each local view (`VfxMessage::Caption`, a boss's last
    // word). Every frame, so a caption goes when its time is up.
    app.add_systems(Update, crate::hud::show_view_captions.run_if(session_world_exists));
    app.add_systems(
        Update,
        particle_art::draw_particle_art
            .before(update_particles)
            .run_if(not(resource_exists::<particle_art::ParticleArt>)),
    );
    app.add_systems(
        Update,
        (
            update_particles.run_if(any_with_component::<ParticleVisual>),
            update_beams.run_if(any_with_component::<BeamVisual>),
            update_effects.run_if(any_with_component::<EffectVisual>),
            update_impacts.run_if(any_with_component::<ImpactVisual>),
            light::update_light_pieces.run_if(any_with_component::<light::LightPiece>),
            update_speech_bubbles.run_if(any_with_component::<SpeechBubbleVisual>),
            portal_fault::update_portal_fault_glyphs.run_if(any_with_component::<PortalFaultGlyphVisual>),
        )
            .chain()
            // In the frame it opens, or a particle is a flat square until the
            // next one. A burst each tick would always show some.
            .after(vfx_spawn_messages)
            .before(crate::rendering::WorldLabelLayoutSet)
            .run_if(session_world_exists),
    );
}

#[cfg(test)]
mod install_tests {
    /// The installer registers all three stages of the FX pipeline.
    ///
    /// The app suite is headless and checks no visual outcome, so removing the
    /// `install_fx_pipeline` call would not fail it. This test checks the
    /// installer directly.
    ///
    /// It checks by count: dropping a system or a `.chain()` edge is otherwise
    /// silent. It does not check edges, because Bevy strips system names without
    /// its `debug` feature, so an edge assertion would pass vacuously.
    #[test]
    fn the_fx_installer_registers_every_stage() {
        use bevy::prelude::*;

        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        super::install_fx_pipeline(&mut app);

        let mut update = app
            .world_mut()
            .resource_mut::<bevy::ecs::schedule::Schedules>()
            .remove(Update)
            .expect("the installer added systems to Update");
        update
            .initialize(app.world_mut())
            .expect("the Update schedule initializes");
        // Twenty-two: the thirteen registered systems plus the nine
        // `apply_deferred` sync points Bevy inserts between chained members.
        // They cannot be filtered out, because without the `debug` feature
        // every system name is a placeholder. If Bevy changes its sync-point
        // policy, update this count.
        assert_eq!(
            update.systems_len(),
            22,
            "the FX pipeline lost a stage in the carve: 3 request systems + \
             vfx_spawn_messages + the view captions + the particle atlas + \
             7 ageing systems, plus 9 \
             Bevy sync points"
        );
    }

    /// An ageing stage still runs while a visual of its kind exists. Each
    /// stage is gated on its own component, so a gate naming the wrong one
    /// would leave its visuals on screen forever.
    #[test]
    fn an_expired_visual_of_each_kind_is_still_removed() {
        use super::*;
        use ambition_platformer2d_shared_tangle::lifecycle::{SessionRoot, SessionScopeId};

        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.add_plugins(MinimalPlugins);
        app.add_message::<FireworksRequest>();
        app.add_message::<FxRequest>();
        app.add_message::<VfxInRoom>();
        super::install_fx_pipeline(&mut app);
        app.world_mut().spawn(SessionRoot(SessionScopeId(0)));
        let at = ae::Vec2::ZERO;
        let particle = app
            .world_mut()
            .spawn((
                ParticleVisual {
                    kind: ParticleKind::Spark,
                    pos: at,
                    vel: at,
                    age: 1.0,
                    lifetime: 1.0,
                    radius: 1.0,
                    rgba: [1.0; 4],
                    gravity: 0.0,
                    drag: 0.0,
                },
                Transform::default(),
                Sprite::default(),
            ))
            .id();
        let beam = app
            .world_mut()
            .spawn((
                BeamVisual { base: at, toward: at, length: 1.0, width: 1.0, rgba: [1.0; 4], age: 1.0, lifetime: 1.0 },
                Transform::default(),
                Sprite::default(),
            ))
            .id();
        let impact = app
            .world_mut()
            .spawn((
                ImpactVisual { pos: at, age: 1.0, duration: 1.0, radius: 1.0 },
                Transform::default(),
                Sprite::default(),
            ))
            .id();
        app.update();
        for (kind, entity) in [("particle", particle), ("beam", beam), ("impact", impact)] {
            assert!(app.world().get_entity(entity).is_err(), "an expired {kind} was left on screen");
        }
    }
}
