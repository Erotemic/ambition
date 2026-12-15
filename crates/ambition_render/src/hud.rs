//! Always-on player HUD: health, mana, and money meters (visible build).
//!
//! A small bottom-left overlay drawn with Bevy UI: a red **health** bar, a
//! blue **mana** bar, and a gold **money** readout. Separate from the
//! debug/quest text HUD (`app/hud.rs`); this is the always-visible
//! player-facing status widget.
//!
//! Mana is a spendable resource where the experience declares it: the mana
//! regeneration system refills the body's banked Mana, so charge attacks and
//! the fireball draw it down and it recovers. Money comes from
//! `PickupKind::Currency` pickups credited to the body wallet. This module
//! only reads the sim-built [`ambition_sim_view::ViewHudFacts`] of each view;
//! it never queries live body clusters.
//!
//! Each local view has its own HUD (Q150), placed in that view's part of the
//! gameplay rectangle and showing the body that view follows.

/// The declared-HUD renderer: whatever the active route's game declared.
pub mod declared;

use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::{
    gameplay_presentation::{
        ActiveHudDeclaration, ResolvedGameplayPresentation, ScreenOccluder, SurroundRegion,
    },
    lifecycle::{ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt},
    markers::{PlayerEntity, PrimaryPlayer},
};
use ambition_characters::control::PlayerSlot;
use ambition_sim_view::{LocalView, LocalViewId, SharedViewHudFacts, ViewHudFacts, ViewHudSeat, ViewPlacement};

/// Bar width / height in logical px.
const BAR_W: f32 = 168.0;
const BAR_H: f32 = 13.0;

/// Where the HUD sits when it overlays gameplay: top-left, clear of the
/// bottom-left movement stick.
///
/// Public so an assembled test can tell the two placements apart. On a wide
/// pillarboxed display the overlay anchor can land in the surround anyway, so
/// "clear of the gameplay rect" cannot tell "placed" from "never moved"; the
/// anchor can.
pub const OVERLAY_ANCHOR: Vec2 = Vec2::new(16.0, 34.0);

/// Breathing room between the HUD and the edges of whatever region holds it.
pub const HUD_MARGIN: f32 = 12.0;

/// What the HUD needs to be legible. A smaller surround region is refused,
/// not squeezed: a clipped health bar is worse than one over the world.
const HUD_MIN: Vec2 = Vec2::new(BAR_W + HUD_MARGIN * 2.0, 96.0);

/// Root container for the player HUD overlay.
#[derive(Component)]
pub struct PlayerHudRoot;

/// The local view a HUD node shows (Q150). The root and each node that
/// [`update_player_hud`] writes carry it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudOfView(pub Entity);

/// The seat a HUD shows, for the HUD of another participant on a shared view
/// ([`SharedViewHudFacts`]). A HUD without it shows its view's own subject.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudOfSeat(pub PlayerSlot);

/// The vertical distance between two HUDs whose views start at one point.
const HUD_STACK: f32 = HUD_MIN.y;

/// The colored fill inside the health bar (width = HP fraction).
#[derive(Component)]
pub struct HealthFill;
/// The colored fill inside the mana bar (width = mana fraction).
#[derive(Component)]
pub struct ManaFill;
/// "HP cur/max" overlay label.
#[derive(Component)]
pub struct HealthLabel;
/// "MP cur" overlay label.
#[derive(Component)]
pub struct ManaLabel;
/// "$balance" money readout.
#[derive(Component)]
pub struct MoneyLabel;
/// "P1", "P2": whose HUD this is. Shown only while two or more HUDs are on
/// the screen, because one HUD can only be the player's own.
#[derive(Component)]
pub struct HudSeatLabel;

/// Spawn one HUD for each local view that has none, and one for each other
/// participant on a shared view ([`SharedViewHudFacts`]), from the first frame
/// a primary player exists. Remove the HUD of a view that closed and of a
/// participant who left the view.
pub fn spawn_player_hud(
    mut commands: Commands,
    active_session: Option<Res<ActiveSessionScope>>,
    players: Query<(), (With<PlayerEntity>, With<PrimaryPlayer>)>,
    views: Query<(Entity, &LocalViewId, Option<&SharedViewHudFacts>), With<LocalView>>,
    existing: Query<(Entity, &HudOfView, Option<&HudOfSeat>), With<PlayerHudRoot>>,
) {
    let on_view = |view: Entity, seat: Option<PlayerSlot>| match (views.get(view), seat) {
        (Err(_), _) => false,
        (Ok(_), None) => true,
        (Ok((_, _, shared)), Some(seat)) => {
            shared.is_some_and(|shared| shared.0.iter().any(|(slot, _)| *slot == seat))
        }
    };
    for (root, of, seat) in &existing {
        if !on_view(of.0, seat.map(|seat| seat.0)) {
            commands.entity(root).try_despawn();
        }
    }
    if players.is_empty() {
        return;
    }
    let mut unserved: Vec<(LocalViewId, Entity, Option<PlayerSlot>)> = views
        .iter()
        .flat_map(|(view, id, shared)| {
            let seats = shared.map_or(Vec::new(), |shared| {
                shared.0.iter().map(|(slot, _)| Some(*slot)).collect()
            });
            std::iter::once(None)
                .chain(seats)
                .map(move |seat| (*id, view, seat))
        })
        .filter(|(_, view, seat)| {
            !existing
                .iter()
                .any(|(_, of, has)| of.0 == *view && has.map(|has| has.0) == *seat)
        })
        .collect();
    if unserved.is_empty() {
        return;
    }
    unserved.sort_unstable();
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        // A shell host can keep a player for one deferred teardown frame. Do
        // not create gameplay UI without a live session owner.
        return;
    };
    for (_, view, seat) in unserved {
        spawn_hud_of_view(&mut commands, session_scope, view, seat);
    }
}

fn spawn_hud_of_view(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    view: Entity,
    seat: Option<PlayerSlot>,
) {
    let of = HudOfView(view);
    // The HUD of another participant on a shared view says whose it is.
    let tag = move |entity: &mut EntityCommands| {
        if let Some(seat) = seat {
            entity.insert(HudOfSeat(seat));
        }
    };
    let track = Color::srgba(0.05, 0.06, 0.09, 0.85);
    let bar_node = || Node {
        width: Val::Px(BAR_W),
        height: Val::Px(BAR_H),
        ..default()
    };
    let fill_node = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    let overlay_label = || Node {
        position_type: PositionType::Absolute,
        left: Val::Px(6.0),
        top: Val::Px(0.0),
        ..default()
    };

    let mut root = commands.spawn_session_scoped(
            session_scope,
            (
                PlayerHudRoot,
                of,
                Node {
                    position_type: PositionType::Absolute,
                    // Start at the overlay anchor; `place_player_hud` moves it into
                    // the reserved surround on the first frame if the profile has one.
                    left: Val::Px(OVERLAY_ANCHOR.x),
                    top: Val::Px(OVERLAY_ANCHOR.y),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                },
                Name::new("Player HUD"),
                // Generic screen occupancy from this node's computed layout. The
                // resolver does not place the HUD, so the HUD is a producer: it
                // says what it is, and the host derives where it is.
                ScreenOccluder::hud(),
            ),
        );
    tag(&mut root);
    root.with_children(|root| {
            // Whose HUD this is, while HUDs stack (`update_player_hud`).
            tag(&mut root.spawn((
                HudSeatLabel,
                of,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.92, 0.94, 1.0)),
                Visibility::Hidden,
            )));
            // Health bar (red fill + HP label).
            root.spawn((bar_node(), BackgroundColor(track)))
                .with_children(|bar| {
                    tag(&mut bar.spawn((
                        HealthFill,
                        of,
                        fill_node.clone(),
                        BackgroundColor(Color::srgb(0.90, 0.26, 0.32)),
                    )));
                    tag(&mut bar.spawn((
                        HealthLabel,
                        of,
                        overlay_label(),
                        Text::new("HP"),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.98, 0.96, 0.98)),
                    )));
                });
            // Mana bar (blue fill + MP label).
            root.spawn((bar_node(), BackgroundColor(track)))
                .with_children(|bar| {
                    tag(&mut bar.spawn((
                        ManaFill,
                        of,
                        fill_node.clone(),
                        BackgroundColor(Color::srgb(0.30, 0.58, 1.0)),
                    )));
                    tag(&mut bar.spawn((
                        ManaLabel,
                        of,
                        overlay_label(),
                        Text::new("MP"),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.96, 0.98, 1.0)),
                    )));
                });
            // Money readout.
            tag(&mut root.spawn((
                MoneyLabel,
                of,
                Text::new("$0"),
                TextFont {
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.86, 0.42)),
            )));
        });
}

/// Put the HUD in the reserved surround when the active profile offers one.
///
/// Ask the resolved layout for a named region, use it if the HUD fits, and
/// otherwise keep overlaying. A HUD knows its own size.
///
/// [`ResolvedControlRegions::hud`]:
///     ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedControlRegions::hud
///
/// Each HUD is placed in the part of the gameplay rectangle its view takes.
/// The HUD of a view that starts where the gameplay rectangle starts uses the
/// surround or the overlay anchor, as above. Another view's HUD overlays at
/// the overlay anchor inside its view. HUDs that start at one point (of views
/// that start at one point, or of the participants on one shared view) are
/// stacked in view order and then in seat order, so no HUD covers another.
#[allow(clippy::type_complexity)]
/// One view's caption: large words across its view, a little above the
/// middle (`VfxMessage::Caption`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewCaptionText(pub Entity);

/// The caption text's size, in logical px.
const CAPTION_FONT: f32 = 64.0;

/// The captions up: the live room each is for (`None`: every room), its
/// words, and the time it goes.
#[derive(Default)]
pub struct CaptionsUp(Vec<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, String, f64)>);

/// Show each caption (`VfxMessage::Caption`) over each local view that frames
/// its room: a node per view that shows one, and none for a view that shows
/// none. A later caption for a room replaces an earlier one.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn show_view_captions(
    mut commands: Commands,
    active_session: Option<Res<ActiveSessionScope>>,
    mut messages: MessageReader<ambition_vfx::VfxInRoom>,
    mut up: Local<CaptionsUp>,
    time: Res<Time>,
    frames: Option<Res<crate::rendering::PresentedViewFrames>>,
    views: Query<(Entity, Option<&ViewPlacement>), With<LocalView>>,
    mut drawn: Query<(Entity, &ViewCaptionText, &mut Text, &mut Node)>,
    presentation: Option<Res<ResolvedGameplayPresentation>>,
    ui_fonts: Option<Res<crate::ui_fonts::UiFonts>>,
) {
    let now = time.elapsed_secs_f64();
    for message in messages.read() {
        if let ambition_vfx::VfxMessage::Caption { text, seconds } = &message.vfx {
            up.0.retain(|(room, ..)| *room != message.room);
            up.0.push((message.room, text.clone(), now + f64::from(*seconds)));
        }
    }
    up.0.retain(|(.., until)| *until > now);
    let words_for = |view: Entity| {
        let room = frames.as_deref().and_then(|frames| frames.of(view)).map(|frame| frame.room);
        up.0.iter()
            .rev()
            .find(|(caption_room, ..)| caption_room.is_none() || *caption_room == room)
            .map(|(_, words, _)| words.as_str())
    };
    let place = |node: &mut Node, placement: Option<&ViewPlacement>| {
        let Some(gameplay) = presentation.as_deref().map(|presentation| presentation.gameplay_rect) else {
            return;
        };
        let (min, size) = placement.copied().unwrap_or_default().carve(gameplay.min, gameplay.size());
        let (left, top, width) = (Val::Px(min.x), Val::Px(min.y + 0.32 * size.y), Val::Px(size.x));
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
        if node.width != width {
            node.width = width;
        }
    };
    let mut served = Vec::new();
    for (entity, of, mut text, mut node) in &mut drawn {
        let (Ok((_, placement)), Some(words)) = (views.get(of.0), words_for(of.0)) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if text.0 != words {
            text.0 = words.to_owned();
        }
        place(&mut node, placement);
        served.push(of.0);
    }
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    for (view, placement) in &views {
        let Some(words) = words_for(view) else {
            continue;
        };
        if served.contains(&view) {
            continue;
        }
        let font = ui_fonts
            .as_deref()
            .map(|fonts| fonts.text_font(CAPTION_FONT, crate::ui_fonts::UiFontWeight::Semibold))
            .unwrap_or(TextFont { font_size: FontSize::Px(CAPTION_FONT), ..default() });
        let mut node = Node { position_type: PositionType::Absolute, justify_content: JustifyContent::Center, ..default() };
        place(&mut node, placement);
        commands.spawn_session_scoped(
            session_scope,
            (
                ViewCaptionText(view),
                node,
                Text::new(words),
                font,
                TextLayout::justify(Justify::Center),
                TextColor(Color::srgb(1.0, 0.86, 0.3)),
                TextShadow { offset: Vec2::new(3.0, 3.0), color: Color::srgba(0.0, 0.0, 0.0, 0.85) },
                ZIndex(37),
                Name::new("Caption"),
            ),
        );
    }
}

/// One view's box of overheard lines (`VfxMessage::Overheard`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewOverheardBox(pub Entity);

/// The overheard text's size, in logical px.
const OVERHEARD_FONT: f32 = 22.0;
/// How many of a room's latest lines stay up together.
const OVERHEARD_LINES: usize = 2;

/// The overheard lines up: each line's live room, speaker, words, and the time
/// it goes.
#[derive(Default)]
pub struct OverheardUp(Vec<(Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, String, String, f64)>);

/// Show the lines the player overhears (`VfxMessage::Overheard`) in a box low
/// on each local view that frames their room. The box is presentation only:
/// it takes no input and holds nobody, so the player keeps playing while
/// people nearby talk. It goes when its last line does.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn show_overheard_lines(
    mut commands: Commands,
    active_session: Option<Res<ActiveSessionScope>>,
    mut messages: MessageReader<ambition_vfx::VfxInRoom>,
    mut up: Local<OverheardUp>,
    time: Res<Time>,
    frames: Option<Res<crate::rendering::PresentedViewFrames>>,
    views: Query<(Entity, Option<&ViewPlacement>), With<LocalView>>,
    mut drawn: Query<(Entity, &ViewOverheardBox, &mut Text, &mut Node)>,
    presentation: Option<Res<ResolvedGameplayPresentation>>,
    ui_fonts: Option<Res<crate::ui_fonts::UiFonts>>,
) {
    let now = time.elapsed_secs_f64();
    for message in messages.read() {
        if let ambition_vfx::VfxMessage::Overheard { speaker, text, seconds } = &message.vfx {
            up.0.push((message.room, speaker.clone(), text.clone(), now + f64::from(*seconds)));
        }
    }
    up.0.retain(|(.., until)| *until > now);
    let words_for = |view: Entity| {
        let room = frames.as_deref().and_then(|frames| frames.of(view)).map(|frame| frame.room);
        let lines: Vec<String> = up.0.iter()
            .filter(|(line_room, ..)| line_room.is_none() || *line_room == room)
            .map(|(_, speaker, words, _)| format!("{speaker}: {words}"))
            .collect();
        let start = lines.len().saturating_sub(OVERHEARD_LINES);
        (!lines.is_empty()).then(|| lines[start..].join("\n"))
    };
    let place = |node: &mut Node, placement: Option<&ViewPlacement>| {
        let Some(gameplay) = presentation.as_deref().map(|presentation| presentation.gameplay_rect) else {
            return;
        };
        let (min, size) = placement.copied().unwrap_or_default().carve(gameplay.min, gameplay.size());
        let width = (size.x * 0.62).min(820.0);
        let (left, top, width) = (Val::Px(min.x + (size.x - width) * 0.5), Val::Px(min.y + 0.70 * size.y), Val::Px(width));
        if node.left != left {
            node.left = left;
        }
        if node.top != top {
            node.top = top;
        }
        if node.width != width {
            node.width = width;
        }
    };
    let mut served = Vec::new();
    for (entity, of, mut text, mut node) in &mut drawn {
        let (Ok((_, placement)), Some(words)) = (views.get(of.0), words_for(of.0)) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if text.0 != words {
            text.0 = words;
        }
        place(&mut node, placement);
        served.push(of.0);
    }
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    for (view, placement) in &views {
        let Some(words) = words_for(view) else {
            continue;
        };
        if served.contains(&view) {
            continue;
        }
        let font = ui_fonts
            .as_deref()
            .map(|fonts| fonts.text_font(OVERHEARD_FONT, crate::ui_fonts::UiFontWeight::Regular))
            .unwrap_or(TextFont { font_size: FontSize::Px(OVERHEARD_FONT), ..default() });
        let mut node = Node {
            position_type: PositionType::Absolute,
            padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
            ..default()
        };
        place(&mut node, placement);
        commands.spawn_session_scoped(
            session_scope,
            (
                ViewOverheardBox(view),
                node,
                Text::new(words),
                font,
                TextLayout::justify(Justify::Left),
                TextColor(Color::srgb(0.95, 0.93, 0.86)),
                BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.72)),
                ZIndex(36),
                Name::new("Overheard lines"),
            ),
        );
    }
}

pub fn place_player_hud(
    presentation: Res<ResolvedGameplayPresentation>,
    views: Query<(&LocalViewId, Option<&ViewPlacement>), With<LocalView>>,
    mut roots: Query<(Entity, &mut Node, Option<&HudOfView>, Option<&HudOfSeat>), With<PlayerHudRoot>>,
) {
    // Left surround: status bars read left to right from the edge they use
    // when overlaying.
    let region = presentation
        .prefers_surround_hud()
        .then(|| presentation.hud_region(SurroundRegion::Left))
        .flatten()
        .filter(|rect| rect.width() >= HUD_MIN.x && rect.height() >= HUD_MIN.y);

    let base = match region {
        Some(rect) => rect.min + Vec2::splat(HUD_MARGIN),
        None => OVERLAY_ANCHOR,
    };
    let gameplay = presentation.gameplay_rect;
    let offset_of = |placement: Option<&ViewPlacement>| {
        placement.copied().unwrap_or_default().carve(gameplay.min, gameplay.size()).0 - gameplay.min
    };
    // Each HUD of a live view: where its view starts, and its stacking order.
    let placed: Vec<(Entity, Vec2, (LocalViewId, Entity, Option<PlayerSlot>))> = roots
        .iter()
        .filter_map(|(root, _, of, seat)| {
            let of = of?;
            let (id, placement) = views.get(of.0).ok()?;
            Some((root, offset_of(placement), (*id, of.0, seat.map(|seat| seat.0))))
        })
        .collect();
    for (root, mut node, _, _) in &mut roots {
        let anchor = match placed.iter().find(|(placed, ..)| *placed == root) {
            None => base,
            Some((_, offset, order)) => {
                let below = placed
                    .iter()
                    .filter(|(_, other_offset, other_order)| {
                        other_offset == offset && other_order < order
                    })
                    .count();
                let start = if *offset == Vec2::ZERO {
                    base
                } else {
                    gameplay.min + *offset + OVERLAY_ANCHOR
                };
                start + Vec2::new(0.0, below as f32 * HUD_STACK)
            }
        };
        if node.left != Val::Px(anchor.x) {
            node.left = Val::Px(anchor.x);
        }
        if node.top != Val::Px(anchor.y) {
            node.top = Val::Px(anchor.y);
        }
    }
}

/// This built-in HP/MP/$ row is Ambition's own HUD (see the module docs).
/// Hide it when the active route's game declares its own HUD (Sanic's rings,
/// Mary-O's score, coins, and lives), so vitals bars never overlay a game with
/// no health or mana. Ambition declares no custom HUD, so its row stays. A
/// game that wants vitals can declare its own health slot.
///
/// Presentation only (a `Node.display` toggle), outside any sim or rollback
/// concern.
pub fn toggle_builtin_hud_for_declared_games(
    active: Res<ActiveHudDeclaration>,
    mut roots: Query<&mut Node, With<PlayerHudRoot>>,
) {
    let want = if active.0.is_none() {
        Display::Flex
    } else {
        Display::None
    };
    for mut node in &mut roots {
        if node.display != want {
            node.display = want;
        }
    }
}

/// How long the purse shows what it just lost.
const PURSE_LOSS_SHOWN_S: f32 = 2.5;

/// The purse's readout: "$70", or in debt (a death's fee it could not pay)
/// "-$30 owed"; with a loss just taken, its size after it ("$70  -50").
fn purse_text(balance: i32, loss: Option<i32>) -> String {
    let amount = if balance < 0 {
        format!("-${} owed", balance.unsigned_abs())
    } else {
        format!("${balance}")
    };
    match loss {
        Some(loss) if loss > 0 => format!("{amount}  -{loss}"),
        _ => amount,
    }
}

/// Mirror each view's meters into the HUD widgets of that view each frame:
/// bar widths follow the fractions, labels show the numbers.
///
/// Every stat is a body stat of the body the view follows
/// ([`ViewHudFacts`]), so while possessing another body the HUD shows that
/// body's HP, MP, and purse. The wallet is `Option` because not every body
/// has one; no wallet reads `$0`. A view whose body did not resolve
/// (`present == false`) holds its last drawn state.
#[allow(clippy::type_complexity)]
pub fn update_player_hud(
    returns: Option<Res<ambition_sim_view::PartyReturnPrompts>>,
    views: Query<(&ViewHudFacts, Option<&SharedViewHudFacts>, Option<&ViewHudSeat>)>,
    roots: Query<(), With<PlayerHudRoot>>,
    mut fills: ParamSet<(
        Query<(&mut Node, &HudOfView, Option<&HudOfSeat>), With<HealthFill>>,
        Query<(&mut Node, &HudOfView, Option<&HudOfSeat>), With<ManaFill>>,
    )>,
    mut labels: ParamSet<(
        Query<(&mut Text, &HudOfView, Option<&HudOfSeat>), With<HealthLabel>>,
        Query<(&mut Text, &HudOfView, Option<&HudOfSeat>), With<ManaLabel>>,
        Query<(Entity, &mut Text, &HudOfView, Option<&HudOfSeat>), With<MoneyLabel>>,
        Query<(&mut Text, &mut Visibility, &HudOfView, Option<&HudOfSeat>), With<HudSeatLabel>>,
    )>,
    time: Option<Res<Time>>,
    // Each purse label's last balance, and the loss it shows and for how
    // much longer.
    mut purse_losses: Local<std::collections::HashMap<Entity, (i32, i32, f32)>>,
) {
    let dt = time.as_deref().map_or(0.0, Time::delta_secs);
    let facts_of = |of: &HudOfView, seat: Option<&HudOfSeat>| {
        let (own, shared, _) = views.get(of.0).ok()?;
        let facts = match seat {
            None => own.0,
            Some(seat) => shared?
                .0
                .iter()
                .find(|(slot, _)| *slot == seat.0)
                .map(|(_, facts)| *facts)?,
        };
        facts.present.then_some(facts)
    };
    for (mut node, of, seat) in &mut fills.p0() {
        if let Some(facts) = facts_of(of, seat) {
            let hp_frac = if facts.hp_max > 0 {
                (facts.hp_current as f32 / facts.hp_max as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let width = Val::Percent(hp_frac * 100.0);
            if node.width != width {
                node.width = width;
            }
        }
    }
    for (mut node, of, seat) in &mut fills.p1() {
        if let Some(facts) = facts_of(of, seat) {
            let width = Val::Percent(facts.mana.map_or(0.0, |mana| mana.fraction()) * 100.0);
            if node.width != width {
                node.width = width;
            }
        }
    }
    for (mut text, of, seat) in &mut labels.p0() {
        if let Some(facts) = facts_of(of, seat) {
            set_text_if_changed(
                &mut text,
                format!("HP {}/{}", facts.hp_current, facts.hp_max),
            );
        }
    }
    for (mut text, of, seat) in &mut labels.p1() {
        if let Some(facts) = facts_of(of, seat) {
            let label = match facts.mana {
                Some(mana) => format!("MP {}", mana.current as i32),
                // A body with no Mana reads as such, not as an empty pool.
                None => "MP -".to_owned(),
            };
            set_text_if_changed(&mut text, label);
        }
    }
    for (label, mut text, of, seat) in &mut labels.p2() {
        if let Some(facts) = facts_of(of, seat) {
            let (last, loss, left) = purse_losses.entry(label).or_insert((facts.balance, 0, 0.0));
            if facts.balance < *last {
                // A purse that drops says by how much: a death's fee, a
                // purchase. A second drop while one shows adds to it.
                *loss = if *left > 0.0 { *loss + (*last - facts.balance) } else { *last - facts.balance };
                *left = PURSE_LOSS_SHOWN_S;
            }
            *last = facts.balance;
            *left = (*left - dt).max(0.0);
            set_text_if_changed(&mut text, purse_text(facts.balance, (*left > 0.0).then_some(*loss)));
        }
    }
    // Whose each HUD is, while more than one is on the screen. The HUD of
    // another participant on a shared view names its seat; a view's own HUD
    // names the seat of the body it shows.
    let stacked = roots.iter().nth(1).is_some();
    for (mut text, mut visibility, of, seat) in &mut labels.p3() {
        let slot = match seat {
            Some(seat) => Some(seat.0),
            None => views.get(of.0).ok().and_then(|(_, _, own)| own.and_then(|own| own.0)),
        };
        let shown = match slot.filter(|_| stacked) {
            Some(slot) => {
                let prompt = returns.as_deref().and_then(|returns| returns.0.get(&slot));
                let label = format!("P{}", u16::from(slot.0) + 1);
                set_text_if_changed(&mut text, prompt.map_or_else(|| label.clone(), |prompt| format!("{label}  {prompt}")));
                Visibility::Inherited
            }
            None => Visibility::Hidden,
        };
        visibility.set_if_neq(shown);
    }
}

/// Write `next` only when it differs. It takes the `Mut` itself: a `&mut Text`
/// made from a `Mut<Text>` marks the text changed before any compare, and a
/// changed `Text` is measured and laid out again.
fn set_text_if_changed(text: &mut Mut<Text>, next: String) {
    if text.as_str() != next.as_str() {
        text.0 = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{
        SessionScopePlugin, SessionScopeRetired, SessionScopedEntity,
    };

    use ambition_platformer2d_shared_tangle::gameplay_presentation::{
        profiles, resolve_gameplay_presentation, ControlFootprints, GameplayPresentationInput,
        PresentationEnvironment, ScreenInsets, ScreenRect,
    };

    /// Resolve a real declared profile at a real display size.
    fn layout(
        display: Vec2,
        profiles: ambition_platformer2d_shared_tangle::gameplay_presentation::GameplayPresentationProfiles,
        environment: PresentationEnvironment,
    ) -> ResolvedGameplayPresentation {
        resolve_gameplay_presentation(GameplayPresentationInput {
            display_px: display,
            safe_area_insets: ScreenInsets::ZERO,
            profile: profiles.for_environment(environment),
            occlusions: &[],
            control_footprints: ControlFootprints::default(),
        })
    }

    fn placed_at(presentation: ResolvedGameplayPresentation) -> Vec2 {
        let mut app = App::new();
        app.insert_resource(presentation);
        app.world_mut().spawn((
            PlayerHudRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(OVERLAY_ANCHOR.x),
                top: Val::Px(OVERLAY_ANCHOR.y),
                ..default()
            },
        ));
        app.add_systems(Update, place_player_hud);
        app.update();

        let mut roots = app
            .world_mut()
            .query_filtered::<&Node, With<PlayerHudRoot>>();
        let node = roots.single(app.world()).expect("the HUD root");
        let px = |value| match value {
            Val::Px(px) => px,
            other => panic!("expected Px, got {other:?}"),
        };
        Vec2::new(px(node.left), px(node.top))
    }

    /// A profile that reserves surround for the HUD gets the HUD placed there.
    #[test]
    fn a_reserved_surround_profile_puts_the_hud_in_the_surround() {
        // 16:9 leaves 4:3 gameplay 1440 wide, so each side surround is 240px:
        // room for the 168px bars plus margins.
        let display = Vec2::new(1920.0, 1080.0);
        let presentation = layout(
            display,
            profiles::fixed_four_by_three(),
            PresentationEnvironment::Desktop,
        );

        let region = presentation
            .hud_region(SurroundRegion::Left)
            .expect("a 4:3 viewport on 16:9 leaves a left HUD region");
        let anchor = placed_at(presentation.clone());

        assert_eq!(
            anchor,
            region.min + Vec2::splat(HUD_MARGIN),
            "the HUD must occupy the region it asked for",
        );
        let occupied = ScreenRect::from_min_size(anchor, Vec2::new(BAR_W, HUD_MIN.y));
        assert!(
            !occupied.overlaps(presentation.gameplay_rect),
            "and therefore stop covering the world: {occupied:?} vs {:?}",
            presentation.gameplay_rect,
        );
    }

    /// A full-bleed profile has no surround, so the HUD keeps overlaying, as
    /// before for every game that did not ask for reserved HUD space.
    #[test]
    fn a_full_bleed_profile_leaves_the_hud_overlaying() {
        let presentation = layout(
            Vec2::new(1920.0, 1080.0),
            profiles::adaptive_platformer(),
            PresentationEnvironment::Desktop,
        );
        assert!(presentation.hud_region(SurroundRegion::Left).is_none());
        assert_eq!(placed_at(presentation), OVERLAY_ANCHOR);
    }

    /// A surround too narrow for the bars is refused, not squeezed. A clipped
    /// health bar is worse than one over the world.
    #[test]
    fn a_surround_too_narrow_for_the_hud_falls_back_to_overlay() {
        // Barely wider than 4:3: the gameplay rect takes 1365 of 1400, so
        // each side column is ~17px.
        let presentation = layout(
            Vec2::new(1400.0, 1024.0),
            profiles::fixed_four_by_three(),
            PresentationEnvironment::Desktop,
        );
        let region = presentation
            .hud_region(SurroundRegion::Left)
            .expect("there IS a region, just a narrow one");
        assert!(
            region.width() < HUD_MIN.x,
            "the fixture must actually be too narrow, got {}",
            region.width(),
        );
        assert_eq!(placed_at(presentation), OVERLAY_ANCHOR);
    }

    #[test]
    fn hud_mirrors_the_sim_built_facts() {
        let mut app = App::new();

        // The sim already resolved the followed body's meters into the view's
        // read model; the HUD only consumes it.
        let view = app
            .world_mut()
            .spawn(ViewHudFacts(ambition_sim_view::PlayerHudFacts {
                present: true,
                hp_current: 3,
                hp_max: 10,
                mana: Some(ambition_platformer2d_core::resources::ResourceLevel {
                    current: 12.0,
                    max: 60.0,
                }),
                balance: 7,
            }))
            .id();
        let of = HudOfView(view);

        // Minimal HUD widgets (just the labels this assertion reads).
        app.world_mut().spawn((HealthLabel, of, Text::new("")));
        app.world_mut().spawn((ManaLabel, of, Text::new("")));
        app.world_mut().spawn((MoneyLabel, of, Text::new("")));
        app.world_mut().spawn((HealthFill, of, Node::default()));
        app.world_mut().spawn((ManaFill, of, Node::default()));

        app.add_systems(Update, update_player_hud);
        app.update();

        let mut labels = app
            .world_mut()
            .query::<(&Text, Option<&HealthLabel>, Option<&MoneyLabel>)>();
        let mut hp_text = None;
        let mut money_text = None;
        for (text, is_hp, is_money) in labels.iter(app.world()) {
            if is_hp.is_some() {
                hp_text = Some(text.as_str().to_string());
            }
            if is_money.is_some() {
                money_text = Some(text.as_str().to_string());
            }
        }
        assert_eq!(hp_text.as_deref(), Some("HP 3/10"));
        assert_eq!(money_text.as_deref(), Some("$7"));
    }

    /// Another game declares its own HUD, so vitals never overlay Sanic's rings
    /// or Mary-O's score.
    #[test]
    fn the_builtin_vitals_hud_hides_when_a_game_declares_its_own() {
        use ambition_platformer2d_shared_tangle::gameplay_presentation::{
            HudDeclaration, HudSlotSpec,
        };
        fn display_with(declaration: Option<HudDeclaration>) -> Display {
            let mut app = App::new();
            app.insert_resource(ActiveHudDeclaration(declaration));
            app.world_mut().spawn((PlayerHudRoot, Node::default()));
            app.add_systems(Update, toggle_builtin_hud_for_declared_games);
            app.update();
            let mut roots = app
                .world_mut()
                .query_filtered::<&Node, With<PlayerHudRoot>>();
            roots.single(app.world()).expect("the HUD root").display
        }
        // Ambition declares no custom HUD, so its vitals row shows.
        assert_eq!(display_with(None), Display::Flex);
        // Sanic and Mary-O declare their own HUD, so the vitals row hides.
        assert_eq!(
            display_with(Some(HudDeclaration::new().slot(HudSlotSpec::new("rings")))),
            Display::None,
        );
    }

    #[test]
    fn hud_root_retires_with_its_exact_gameplay_session() {
        let mut app = App::new();
        app.add_plugins(SessionScopePlugin);
        let scope = app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, SessionScopedEntity(scope)));
        app.world_mut().spawn((LocalView, LocalViewId::FIRST));
        app.add_systems(Update, spawn_player_hud);

        app.update();

        let mut owners = app
            .world_mut()
            .query_filtered::<&SessionScopedEntity, With<PlayerHudRoot>>();
        let hud_owners: Vec<_> = owners.iter(app.world()).copied().collect();
        assert_eq!(hud_owners, vec![SessionScopedEntity(scope)]);

        app.world_mut().write_message(SessionScopeRetired(scope));
        app.update();

        let mut roots = app.world_mut().query::<&PlayerHudRoot>();
        assert_eq!(roots.iter(app.world()).count(), 0);
    }

    #[test]
    fn hud_holds_last_state_when_no_body_resolved() {
        let mut app = App::new();
        let view = app.world_mut().spawn(ViewHudFacts::default()).id(); // present: false
        app.world_mut()
            .spawn((HealthLabel, HudOfView(view), Text::new("HP 5/5")));
        app.add_systems(Update, update_player_hud);
        app.update();
        let mut labels = app.world_mut().query::<&Text>();
        let text = labels.iter(app.world()).next().unwrap();
        assert_eq!(text.as_str(), "HP 5/5", "startup frames hold the HUD");
    }

    /// Q150: two views (a split for two live rooms) get two HUDs, each in its
    /// own column and each showing its own view's meters. The control is the
    /// first view's HUD: it keeps the overlay anchor it had alone. When the
    /// second view closes, its HUD goes with it.
    #[test]
    fn each_view_has_its_own_hud_in_its_own_column() {
        let mut app = App::new();
        app.add_plugins(SessionScopePlugin);
        let scope = app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, SessionScopedEntity(scope)));
        let presentation = layout(
            Vec2::new(1920.0, 1080.0),
            profiles::adaptive_platformer(),
            PresentationEnvironment::Desktop,
        );
        let gameplay = presentation.gameplay_rect;
        app.insert_resource(presentation);
        let meters = |hp: i32, balance: i32| {
            ViewHudFacts(ambition_sim_view::PlayerHudFacts {
                present: true,
                hp_current: hp,
                hp_max: 5,
                mana: None,
                balance,
            })
        };
        let alice = app
            .world_mut()
            .spawn((LocalView, LocalViewId::FIRST, ViewPlacement::column(0, 2), meters(3, 7)))
            .id();
        let bob = app
            .world_mut()
            .spawn((LocalView, LocalViewId(1), ViewPlacement::column(1, 2), meters(5, 0)))
            .id();
        app.add_systems(Update, (spawn_player_hud, place_player_hud, update_player_hud).chain());
        app.update();
        app.update();

        let shown = |app: &mut App| {
            let mut roots = app
                .world_mut()
                .query_filtered::<(&HudOfView, &Node), With<PlayerHudRoot>>();
            let px = |value| match value {
                Val::Px(px) => px,
                other => panic!("expected Px, got {other:?}"),
            };
            let placed: std::collections::BTreeMap<Entity, Vec2> = roots
                .iter(app.world())
                .map(|(of, node)| (of.0, Vec2::new(px(node.left), px(node.top))))
                .collect();
            let mut labels = app
                .world_mut()
                .query_filtered::<(&HudOfView, &Text), With<HealthLabel>>();
            let words: std::collections::BTreeMap<Entity, String> = labels
                .iter(app.world())
                .map(|(of, text)| (of.0, text.as_str().to_owned()))
                .collect();
            (placed, words)
        };
        let column = gameplay.min + Vec2::new(gameplay.width() / 2.0, 0.0);
        assert_eq!(
            shown(&mut app),
            (
                [(alice, OVERLAY_ANCHOR), (bob, column + OVERLAY_ANCHOR)].into(),
                [(alice, "HP 3/5".to_owned()), (bob, "HP 5/5".to_owned())].into(),
            ),
            "(each HUD's view and anchor, each HUD's health words) with two views in two columns"
        );

        app.world_mut().entity_mut(bob).despawn();
        app.update();
        let (placed, _) = shown(&mut app);
        assert_eq!(
            placed,
            [(alice, OVERLAY_ANCHOR)].into(),
            "the HUD of a closed view goes with it"
        );
    }

    /// Two HUDs on one screen say whose each is. Alice's view (seat 0) and
    /// Bob's (seat 1) are split, and Cid (seat 2) shares Alice's view: the
    /// three HUDs read P1, P2 and P3. When only Alice's HUD is left, it says
    /// nothing, because one HUD can only be the player's own (the control).
    #[test]
    fn stacked_huds_say_whose_each_is() {
        let mut app = App::new();
        app.add_plugins(SessionScopePlugin);
        let scope = app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, SessionScopedEntity(scope)));
        app.insert_resource(layout(
            Vec2::new(1920.0, 1080.0),
            profiles::adaptive_platformer(),
            PresentationEnvironment::Desktop,
        ));
        let meters = ambition_sim_view::PlayerHudFacts {
            present: true,
            hp_current: 5,
            hp_max: 5,
            mana: None,
            balance: 0,
        };
        let alice = app
            .world_mut()
            .spawn((
                LocalView,
                LocalViewId::FIRST,
                ViewPlacement::column(0, 2),
                ViewHudFacts(meters),
                ViewHudSeat(Some(PlayerSlot(0))),
                SharedViewHudFacts(vec![(PlayerSlot(2), meters)]),
            ))
            .id();
        let bob = app
            .world_mut()
            .spawn((
                LocalView,
                LocalViewId(1),
                ViewPlacement::column(1, 2),
                ViewHudFacts(meters),
                ViewHudSeat(Some(PlayerSlot(1))),
            ))
            .id();
        app.add_systems(Update, (spawn_player_hud, place_player_hud, update_player_hud).chain());
        app.update();
        app.update();
        let named = |app: &mut App| {
            let mut labels = app
                .world_mut()
                .query_filtered::<(&HudOfView, Option<&HudOfSeat>, &Text, &Visibility), With<HudSeatLabel>>();
            let mut named: Vec<(Entity, Option<u8>, String, bool)> = labels
                .iter(app.world())
                .map(|(of, seat, text, visibility)| {
                    (of.0, seat.map(|seat| seat.0 .0), text.as_str().to_owned(), *visibility != Visibility::Hidden)
                })
                .collect();
            named.sort();
            named
        };
        let mut expected = vec![
            (alice, None, "P1".to_owned(), true),
            (alice, Some(2), "P3".to_owned(), true),
            (bob, None, "P2".to_owned(), true),
        ];
        expected.sort();
        assert_eq!(named(&mut app), expected, "(view, shared seat, label, shown) with three HUDs");

        app.world_mut().entity_mut(bob).despawn();
        app.world_mut().entity_mut(alice).insert(SharedViewHudFacts(Vec::new()));
        app.update();
        assert_eq!(
            named(&mut app).into_iter().map(|(of, seat, _, shown)| (of, seat, shown)).collect::<Vec<_>>(),
            vec![(alice, None, false)],
            "one HUD left, and it still says whose it is"
        );
    }

    /// Q150 on a merged screen: Alice and Bob share one view, and each has a
    /// HUD on it. Bob's is stacked under Alice's and shows his meters; the
    /// control is Alice's, at the anchor it has alone. When Bob leaves the
    /// view, his HUD goes with him.
    #[test]
    fn each_participant_on_a_shared_view_has_a_hud() {
        let mut app = App::new();
        app.add_plugins(SessionScopePlugin);
        let scope = app.world_mut().resource_mut::<ActiveSessionScope>().begin();
        app.world_mut()
            .spawn((PlayerEntity, PrimaryPlayer, SessionScopedEntity(scope)));
        app.insert_resource(layout(
            Vec2::new(1920.0, 1080.0),
            profiles::adaptive_platformer(),
            PresentationEnvironment::Desktop,
        ));
        let meters = |hp: i32| ambition_sim_view::PlayerHudFacts {
            present: true,
            hp_current: hp,
            hp_max: 5,
            mana: None,
            balance: 0,
        };
        let bob = PlayerSlot(1);
        let view = app
            .world_mut()
            .spawn((
                LocalView,
                LocalViewId::FIRST,
                ViewHudFacts(meters(3)),
                SharedViewHudFacts(vec![(bob, meters(5))]),
            ))
            .id();
        app.add_systems(Update, (spawn_player_hud, place_player_hud, update_player_hud).chain());
        app.update();
        app.update();

        let shown = |app: &mut App| {
            let mut roots = app
                .world_mut()
                .query_filtered::<(&HudOfView, Option<&HudOfSeat>, &Node), With<PlayerHudRoot>>();
            let mut placed: Vec<(Option<u8>, Val)> = roots
                .iter(app.world())
                .map(|(of, seat, node)| {
                    assert_eq!(of.0, view, "a HUD of another view");
                    (seat.map(|seat| seat.0 .0), node.top)
                })
                .collect();
            placed.sort_by_key(|(seat, _)| *seat);
            let mut labels = app
                .world_mut()
                .query_filtered::<(Option<&HudOfSeat>, &Text), With<HealthLabel>>();
            let mut words: Vec<(Option<u8>, String)> = labels
                .iter(app.world())
                .map(|(seat, text)| (seat.map(|seat| seat.0 .0), text.as_str().to_owned()))
                .collect();
            words.sort();
            (placed, words)
        };
        assert_eq!(
            shown(&mut app),
            (
                vec![
                    (None, Val::Px(OVERLAY_ANCHOR.y)),
                    (Some(1), Val::Px(OVERLAY_ANCHOR.y + HUD_STACK)),
                ],
                vec![(None, "HP 3/5".to_owned()), (Some(1), "HP 5/5".to_owned())],
            ),
            "(each HUD's seat and top, each HUD's health words) on one shared view"
        );

        app.world_mut()
            .entity_mut(view)
            .insert(SharedViewHudFacts(Vec::new()));
        app.update();
        let (placed, _) = shown(&mut app);
        assert_eq!(
            placed,
            vec![(None, Val::Px(OVERLAY_ANCHOR.y))],
            "the HUD of a participant who left the view goes with him"
        );
    }

    /// Two views over one area (no placement: a second camera, or a view
    /// laid over the first) stack their HUDs in view order, so neither
    /// covers the other. The control is the first view's HUD at the anchor
    /// it has alone.
    #[test]
    fn huds_of_two_views_over_one_area_stack() {
        let mut app = App::new();
        app.insert_resource(layout(
            Vec2::new(1920.0, 1080.0),
            profiles::adaptive_platformer(),
            PresentationEnvironment::Desktop,
        ));
        let second = app.world_mut().spawn((LocalView, LocalViewId(1))).id();
        let first = app.world_mut().spawn((LocalView, LocalViewId::FIRST)).id();
        for view in [first, second] {
            app.world_mut().spawn((PlayerHudRoot, HudOfView(view), Node::default()));
        }
        app.add_systems(Update, place_player_hud);
        app.update();
        let mut roots = app
            .world_mut()
            .query_filtered::<(&HudOfView, &Node), With<PlayerHudRoot>>();
        let placed: std::collections::BTreeMap<Entity, (Val, Val)> = roots
            .iter(app.world())
            .map(|(of, node)| (of.0, (node.left, node.top)))
            .collect();
        assert_eq!(
            placed,
            [
                (first, (Val::Px(OVERLAY_ANCHOR.x), Val::Px(OVERLAY_ANCHOR.y))),
                (second, (Val::Px(OVERLAY_ANCHOR.x), Val::Px(OVERLAY_ANCHOR.y + HUD_STACK))),
            ]
            .into(),
            "(each view's HUD anchor) with two views over the whole gameplay area"
        );
    }
}
