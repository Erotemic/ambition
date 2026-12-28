//! Gate-portal presentation: sprite visibility, animation row, and ring charge,
//! driven by the sim's `GatePortalPhases` and keyed by the zone ids in the
//! authored `GatePortalRegistry`. These render systems match props by the
//! render-local [`PropVisual::name`].

use bevy::prelude::*;

use super::actors::{advance_bound_sheet, draw_held_frame, SheetBinding, SheetFramePublication};
use super::primitives::{PortalSprite, PropVisual};
use super::sprite_frame::PreparedSpriteFrame;
use ambition_sprite_sheet::character::{CharacterAnim, CharacterAnimator};
use ambition_time::PresentationTime;
use ambition_platformer2d_world::rooms::{GatePortalPhases, GatePortalRegistry, ShutterPhase, GATE_PORTAL_TIMES};

/// The part of a gate that a prop pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatePart {
    /// The surface of the wormhole.
    Membrane,
    Ring,
}

/// Whether the loaded rooms have a gate. Where they have none, what draws and
/// sounds gates sleeps.
pub fn gates_are_authored(world: &bevy::prelude::World) -> bool {
    world.get_resource::<GatePortalRegistry>().is_some_and(|gates| gates.iter().next().is_some())
}

/// The props that picture gates, found by name (a name is a prop of one portal:
/// `GatePortalRegistry` refuses a second). Kept while no prop and no portal
/// changes: a wide room has hundreds of props and few gates, and each gate
/// system asks each frame.
#[derive(bevy::ecs::system::SystemParam)]
pub struct GateProps<'w, 's> {
    portals: Res<'w, GatePortalRegistry>,
    changed: Query<'w, 's, (), Changed<PropVisual>>,
    props: Query<'w, 's, (Entity, &'static PropVisual)>,
    removed: RemovedComponents<'w, 's, PropVisual>,
    kept: Local<'s, Vec<(Entity, String)>>,
}

impl GateProps<'_, '_> {
    /// Each prop that is `part` of a gate, with the gate's zone. One system asks
    /// for one part.
    pub(crate) fn of(&mut self, part: GatePart) -> &[(Entity, String)] {
        if self.removed.read().count() > 0 || self.portals.is_changed() || !self.changed.is_empty() {
            let zones: bevy::platform::collections::HashMap<&str, &str> = self.portals.iter()
                .map(|(zone, config)| (match part {
                    GatePart::Membrane => config.portal_sprite_name.as_str(),
                    GatePart::Ring => config.ring_sprite_name.as_str(),
                }, zone.as_str()))
                .collect();
            *self.kept = self.props.iter()
                .filter_map(|(entity, prop)| Some((entity, (*zones.get(prop.name.as_str())?).to_owned())))
                .collect();
        }
        &self.kept
    }
}

/// Hide the portal sprite while its phase is `Off`; show it
/// otherwise. Matches the prop entity by [`PropVisual::name`] against
/// `GatePortalConfig::portal_sprite_name`.
pub fn sync_portal_sprite_visibility(
    mut commands: Commands,
    mut gates: GateProps,
    phases: Res<GatePortalPhases>,
    mut sprites: Query<(&mut Visibility, Option<&PortalSprite>)>,
) {
    for (entity, zone_id) in gates.of(GatePart::Membrane) {
        let entity = *entity;
        let Ok((mut vis, marker)) = sprites.get_mut(entity) else { continue };
        let target_visibility = if phases.phase(zone_id) != ShutterPhase::Shut {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if marker.is_none() {
            // `try_insert`: these are room-scoped prop visuals, and room
            // teardown can despawn them before this deferred write lands.
            // Covered by `deferred_write_safety::production_passes`.
            commands.entity(entity).try_insert(PortalSprite);
        }
        if *vis != target_visibility {
            *vis = target_visibility;
        }
    }
}

/// Drive gate-portal animation from its phase.
///
/// `opening` and `closing` are drawn from the phase's own progress
/// ([`ambition_platformer2d_world::rooms::ShutterTimes::progress`]), so the membrane is full size on
/// the tick traversal opens and gone on the tick it closes. `stable` loops on
/// the sheet clock. `PortalSprite` excludes these entities from generic
/// character/prop animation, so this system exclusively owns their animator and
/// atlas frame.
pub fn sync_portal_sprite_animation(
    presentation_time: PresentationTime,
    mut scene: SheetFramePublication,
    mut gates: GateProps,
    phases: Res<GatePortalPhases>,
    // A body going in or coming out ripples the surface (`swallow`, `emit`).
    passages: Option<Res<ambition_sim_view::PassageViews>>,
    mut sprites: Query<(SheetBinding, &mut CharacterAnimator)>,
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRooms,
) {
    let dt = presentation_time.scaled_dt();
    for (entity, zone_id) in gates.of(GatePart::Membrane) {
        let entity = *entity;
        let Ok((mut binding, mut animator)) = sprites.get_mut(entity) else { continue };
        let phase = phases.phase(zone_id);
        // The ripple of the gate in this sprite's own room.
        let ripple = passages.as_ref().and_then(|passages| passages.gate_ripple(rooms.of(entity), zone_id));
        match (phase, ripple) {
            (ShutterPhase::Shut, _) => continue,
            (ShutterPhase::Opening { .. }, _) => {
                animator.request_clip(["opening"], CharacterAnim::Idle);
            }
            (ShutterPhase::Open, Some((row, _))) => animator.request_clip([row], CharacterAnim::Walk),
            (ShutterPhase::Open, None) => animator.request(CharacterAnim::Walk),
            (ShutterPhase::Closing { .. }, _) => {
                animator.request_clip(["closing"], CharacterAnim::Run);
            }
        }
        match (phase, ripple) {
            (ShutterPhase::Open, Some((_, progress))) => animator.slave_clip_to(Some(progress)),
            _ => animator.slave_clip_to(GATE_PORTAL_TIMES.progress(phase)),
        }
        advance_bound_sheet(entity, &mut binding, &mut scene, &mut animator, dt, false);
    }
}

/// Charge the gate ring while the portal opens.
///
/// The `charge` row runs a pulse of light round the plaques, first to last,
/// drawn from the opening's progress, so it reaches the last plaque on the
/// tick the portal opens. The sprite itself does not rotate: the ring stands
/// in its base. At all other times the ring plays its slow `idle` row.
pub fn sync_portal_ring_animation(
    mut commands: Commands,
    presentation_time: PresentationTime,
    mut scene: SheetFramePublication,
    mut gates: GateProps,
    phases: Res<GatePortalPhases>,
    mut rings: Query<(
        SheetBinding,
        &mut CharacterAnimator,
        Option<&PortalSprite>,
    )>,
) {
    let dt = presentation_time.scaled_dt();
    for (entity, zone_id) in gates.of(GatePart::Ring) {
        let entity = *entity;
        let Ok((mut binding, mut animator, marker)) = rings.get_mut(entity) else { continue };
        let phase = phases.phase(zone_id);
        let opening = match phase {
            ShutterPhase::Opening { .. } => GATE_PORTAL_TIMES.progress(phase),
            _ => None,
        };
        if marker.is_none() {
            // `try_insert`: these are room-scoped prop visuals, and room
            // teardown can despawn them before this deferred write lands.
            // Covered by `deferred_write_safety::production_passes`.
            commands.entity(entity).try_insert(PortalSprite);
        }
        match opening {
            Some(_) => animator.request_clip(["charge"], CharacterAnim::Walk),
            None => animator.request(CharacterAnim::Idle),
        }
        animator.slave_clip_to(opening);
        advance_bound_sheet(entity, &mut binding, &mut scene, &mut animator, dt, false);
    }
}

/// The prop kind of the round ring's lit glyphs (`interdimensional_gate_glyphs`):
/// its `lit` row has one frame per symbol, that symbol's glyph ablaze where
/// the ring draws it, and its `bit` and `used` rows one frame per cell of each
/// symbol's position grid (`symbol * 16 + row * 4 + column`), all on the
/// ring's own canvas.
pub const GATE_GLYPHS_PROP_KIND: &str = "gate_glyphs";

/// The prop kind of the lit glyphs of a ring of prop kind `ring_kind`: its
/// kind with the `ring` at its end made `glyphs` (`gate_ring` lights
/// [`GATE_GLYPHS_PROP_KIND`], `triangle_gate_ring` lights
/// `triangle_gate_glyphs`), so each shape of ring lights its own symbols.
/// `None` for a kind that is no ring.
pub fn ring_glyphs_kind(ring_kind: &str) -> Option<String> {
    ring_kind.strip_suffix("ring").map(|stem| format!("{stem}glyphs"))
}

/// The golden angle, in degrees: turns this far apart, one after another,
/// never land near each other on the wheel.
const GOLDEN_ANGLE_DEG: f32 = 137.507_77;

/// The turn of the hue wheel a wormhole to the ring `far` is drawn at (Jon,
/// 2026-10-31: "every destination gate have a unique color / look to it. Not
/// authored - just yet - , but just parameterized somehow"; "Rather portal
/// effect to a destination, the gates themselves can be the same"). The far
/// ring's place in the catalog times the golden angle, so every destination
/// has its own colour and neighbours in the catalog are far apart; the first
/// ring's (and any ring the catalog lacks) is the membrane's own colours.
pub fn wormhole_hue_degrees(catalog: &ambition_platformer2d_world::rooms::GateNetworkCatalog, far: &str) -> f32 {
    let index = catalog.rings.iter().position(|ring| ring.zone == far).unwrap_or(0);
    (index as f32 * GOLDEN_ANGLE_DEG).rem_euclid(360.0)
}

/// Draw each open wormhole in its destination's colour: the membrane of a
/// ring at either end turns by [`wormhole_hue_degrees`] of its destination (a hue shift of the
/// authored membrane, following its frames: `FollowingSpriteEffect`). A ring
/// with no link keeps the colour it had, so its closing row fades in it.
pub fn sync_wormhole_destination_hue(
    mut commands: Commands,
    portals: Res<GatePortalRegistry>,
    network: Option<Res<ambition_platformer2d_world::rooms::GateNetworkState>>,
    catalog: Option<Res<ambition_platformer2d_world::rooms::GateNetworkCatalog>>,
    membranes: Query<(Entity, &PropVisual, Option<&ambition_sprite_fx::FollowingSpriteEffect>)>,
) {
    let (Some(network), Some(catalog)) = (network.as_deref(), catalog.as_deref()) else {
        return;
    };
    for (zone_id, config) in portals.iter() {
        let Some(far) = network
            .route_from(zone_id)
            .map(|link| link.far)
        else {
            continue;
        };
        let degrees = wormhole_hue_degrees(catalog, far);
        for (membrane, prop, current) in &membranes {
            if prop.name != config.portal_sprite_name {
                continue;
            }
            if degrees == 0.0 {
                // The membrane's own colours: its plain sprite draws them.
                if current.is_some() {
                    commands.entity(membrane).remove::<ambition_sprite_fx::FollowingSpriteEffect>();
                }
                continue;
            }
            let effect = ambition_sprite_fx::FollowingSpriteEffect(ambition_sprite_fx::SpriteEffect::HueShift { degrees });
            if current != Some(&effect) {
                commands.entity(membrane).insert(effect);
            }
        }
    }
}

/// What a game lights over each ring, by the ring's zone: frames of the
/// ring's glyph sheet, drawn over it. The game decides what a ring shows
/// (Ambition spells the address being dialed); this draws it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GateRingOverlays {
    pub by_ring: std::collections::BTreeMap<String, Vec<RingOverlay>>,
}

/// One frame over a ring: a row of the ring's glyph sheet, and where along
/// the row (the middle of the frame, as a fraction of the row).
#[derive(Clone, Debug, PartialEq)]
pub struct RingOverlay {
    pub row: String,
    pub at: f32,
}

/// One lit overlay over a ring: a child of the ring's sprite.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(crate::rendering::WorldSprite)]
pub struct GateRingLitGlyph(pub RingOverlay);

fn select_ring_overlay(overlay: &RingOverlay, animator: &mut CharacterAnimator) {
    animator.request_clip([overlay.row.as_str()], CharacterAnim::Idle);
    animator.slave_clip_to(Some(overlay.at));
}

/// Draw each ring's overlays ([`GateRingOverlays`]): one child sprite per
/// overlay, showing its frame of the ring's glyph sheet. An overlay whose row
/// the sheet does not have is not drawn.
pub fn sync_ring_lit_glyphs(
    mut commands: Commands,
    mut scene: SheetFramePublication,
    mut gates: GateProps,
    overlays: Option<Res<GateRingOverlays>>,
    assets: Option<Res<ambition_sprite_sheet::game_assets::GameAssets>>,
    rings: Query<(&PropVisual, Option<&Children>)>,
    mut glyphs: Query<(&GateRingLitGlyph, SheetBinding, &mut CharacterAnimator, Option<&super::actors::BoundSpriteQuality>)>,
) {
    let Some(assets) = assets.as_deref() else {
        return;
    };
    let none = Vec::new();
    for (ring, zone_id) in gates.of(GatePart::Ring) {
        let ring = *ring;
        let Ok((prop, children)) = rings.get(ring) else { continue };
        let wanted = overlays.as_deref().and_then(|overlays| overlays.by_ring.get(zone_id)).unwrap_or(&none);
        // The glyph sheet of this ring's own shape.
        let Some(asset) = ring_glyphs_kind(&prop.kind).and_then(|kind| assets.characters.prop_asset_for_kind(&kind))
        else {
            continue;
        };
        let lit: Vec<&RingOverlay> =
            wanted.iter().filter(|overlay| asset.spec.clip_slot([overlay.row.as_str()]).is_some()).collect();
        let quality = super::actors::BoundSpriteQuality::of(asset);
        let mut shown: Vec<&RingOverlay> = Vec::new();
        for child in children.into_iter().flatten() {
            let Ok((glyph, mut binding, mut animator, bound)) = glyphs.get_mut(*child) else {
                continue;
            };
            let Some(overlay) = lit.iter().find(|overlay| ***overlay == glyph.0) else {
                commands.entity(*child).try_despawn();
                continue;
            };
            shown.push(overlay);
            if bound != Some(&quality) {
                let (next_sprite, next_anchor, next_animator) =
                    super::world::prop_sprite_bundle(prop.draw, [prop.flip_x, prop.flip_y], asset, prop.size);
                binding.rebind(&mut scene, *child, next_sprite, next_anchor);
                *animator = next_animator;
                commands.entity(*child).try_insert(quality);
            }
            select_ring_overlay(overlay, &mut animator);
            advance_bound_sheet(*child, &mut binding, &mut scene, &mut animator, 0.0, false);
        }
        for overlay in lit.iter().filter(|overlay| !shown.contains(overlay)) {
            let (mut sprite, mut anchor, mut animator) =
                super::world::prop_sprite_bundle(prop.draw, [prop.flip_x, prop.flip_y], asset, prop.size);
            select_ring_overlay(overlay, &mut animator);
            draw_held_frame(&mut sprite, &mut animator, &mut anchor, false);
            let mut glyph = commands.spawn((
                animator,
                // Over the ring, by less than the membrane's step.
                Transform::from_xyz(0.0, 0.0, 0.002),
                GateRingLitGlyph((*overlay).clone()),
                quality,
                PortalSprite,
                Name::new(format!("Gate lit {} {:.3}", overlay.row, overlay.at)),
            ));
            let frame = PreparedSpriteFrame { raster: sprite, anchor };
            if scene.plane_enabled() {
                glyph.insert(frame.with_plane());
            } else {
                glyph.insert(frame);
            }
            let glyph = glyph.id();
            commands.entity(ring).add_child(glyph);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sprite_sheet::character::{
        try_load_spec_for_target, CharacterSpriteAsset, SheetTuning,
    };

    const ZONE: &str = "gate_zone";
    const RING: &str = "gate_ring";
    const RING_SHEET: &str = "interdimensional_gate_ring";

    fn catalog_of(zones: &[&str]) -> ambition_platformer2d_world::rooms::GateNetworkCatalog {
        use ambition_platformer2d_world::rooms::{GateNetworkCatalog, GateRing};
        GateNetworkCatalog {
            symbols: 15,
            idle_timeout_secs: 30,
            rings: zones
                .iter().enumerate()
                .map(|(index, zone)| GateRing {
                    zone: (*zone).into(),
                    name: (*zone).into(),
                    facility: "facility".into(),
                    room: "room".into(),
                    address: vec![(index % 15) as u8, (index / 15) as u8],
                    hidden: false,
                    terminal: None,
                    status: Default::default(),
                    busy: None,
                    note: String::new(),
                    kind: Default::default(),
                    reach: None,
                    authority: Default::default(),
                })
                .collect(),
            ..Default::default()
        }
    }

    /// Every destination has its own colour, far from its neighbours'.
    #[test]
    fn each_destination_draws_its_wormhole_in_its_own_colour() {
        let zones: Vec<String> = (0..24).map(|k| format!("ring{k}")).collect();
        let catalog = catalog_of(&zones.iter().map(String::as_str).collect::<Vec<_>>());
        let hues: Vec<f32> = zones.iter().map(|zone| wormhole_hue_degrees(&catalog, zone)).collect();
        assert_eq!(hues[0], 0.0, "the first ring keeps the membrane's own colours");
        for (a, ha) in hues.iter().enumerate() {
            for (b, hb) in hues.iter().enumerate().skip(a + 1) {
                let apart = (ha - hb).abs().min(360.0 - (ha - hb).abs());
                assert!(apart > 5.0, "rings {a} and {b} share a colour: {ha} vs {hb}");
            }
        }
        for pair in hues.windows(2) {
            let apart = (pair[0] - pair[1]).abs().min(360.0 - (pair[0] - pair[1]).abs());
            assert!(apart > 100.0, "neighbours in the catalog look alike: {pair:?}");
        }
    }

    /// Each end shows its own destination. Closing keeps its last colour.
    #[test]
    fn each_end_of_a_link_uses_its_destinations_colour() {
        use ambition_platformer2d_world::rooms::{GateNetworkCatalog, GateNetworkState};
        let mut app = App::new();
        let mut portals = GatePortalRegistry::default();
        portals.try_register("near", "near_switch", "near membrane", "near ring").expect("registers");
        portals.try_register("far", "far_switch", "far membrane", "far ring").expect("registers");
        app.insert_resource(portals);
        app.insert_resource(catalog_of(&["home", "near", "far"]));
        let mut network = GateNetworkState::default();
        network.open_link(app.world().resource::<GateNetworkCatalog>(), "near", "far").unwrap();
        app.insert_resource(network);
        app.add_systems(Update, sync_wormhole_destination_hue);
        let membrane = |app: &mut App, name: &str| {
            app.world_mut()
                .spawn(PropVisual {
                    id: name.into(),
                    kind: "triangle_gate_portal".into(),
                    name: name.into(),
                    size: Vec2::splat(288.0),
                    draw: Default::default(),
                    flip_x: false,
                    flip_y: false,
                })
                .id()
        };
        let near = membrane(&mut app, "near membrane");
        let far = membrane(&mut app, "far membrane");
        app.update();
        let hue = |app: &App, entity| app.world().get::<ambition_sprite_fx::FollowingSpriteEffect>(entity).copied();
        let expected = Some(ambition_sprite_fx::FollowingSpriteEffect(ambition_sprite_fx::SpriteEffect::HueShift {
            degrees: wormhole_hue_degrees(&catalog_of(&["home", "near", "far"]), "far"),
        }));
        assert_eq!(hue(&app, near), expected);
        assert_eq!(hue(&app, far), Some(ambition_sprite_fx::FollowingSpriteEffect(ambition_sprite_fx::SpriteEffect::HueShift {
            degrees: wormhole_hue_degrees(&catalog_of(&["home", "near", "far"]), "near"),
        })));

        app.world_mut().resource_mut::<GateNetworkState>().links.clear();
        app.update();
        assert_eq!(hue(&app, near), expected, "a closing wormhole keeps its colour");
    }

    #[test]
    fn each_shape_of_ring_lights_its_own_glyph_sheet() {
        assert_eq!(ring_glyphs_kind("gate_ring").as_deref(), Some(GATE_GLYPHS_PROP_KIND));
        assert_eq!(ring_glyphs_kind("triangle_gate_ring").as_deref(), Some("triangle_gate_glyphs"));
        assert_eq!(ring_glyphs_kind("gate_portal"), None);
    }

    fn ring_asset(sprite_content: &ambition_sprite_sheet::SpriteContent) -> CharacterSpriteAsset {
        CharacterSpriteAsset {
            texture: Default::default(),
            layout: Default::default(),
            spec: try_load_spec_for_target(&sprite_content, RING_SHEET, &SheetTuning::default())
                .expect("the shipped ring sheet is baked"),
            pages: vec![ambition_sprite_sheet::character::CharacterSpritePage {
                texture: Handle::default(),
                layout: Handle::default(),
            }],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        }
    }

    /// The ring, and the flat atlas index of each `charge` frame.
    fn app_with_a_ring(sprite_content: &ambition_sprite_sheet::SpriteContent) -> (App, Entity, Vec<usize>) {
        let asset = ring_asset(&sprite_content);
        let slot = asset.spec.clip_slot(["charge"]).expect("the ring has a charge row");
        let charge: Vec<usize> = (0..30).map(|f| asset.spec.flat_index_at(slot, f)).collect();
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<ambition_time::ClockState>();
        let mut portals = GatePortalRegistry::default();
        portals
            .try_register(ZONE, "gate_switch", "gate_portal", RING)
            .expect("one portal registers");
        app.insert_resource(portals);
        app.init_resource::<GatePortalPhases>();
        app.add_systems(Update, sync_portal_ring_animation);
        let ring = app
            .world_mut()
            .spawn((
                PropVisual {
                    id: "ring".into(),
                    kind: RING_SHEET.into(),
                    name: RING.into(),
                    size: Vec2::splat(192.0),
                    draw: Default::default(),
                    flip_x: false,
                    flip_y: false,
                },
                Transform::default(),
                Sprite {
                    texture_atlas: Some(TextureAtlas::default()),
                    ..default()
                },
                CharacterAnimator::new(&asset),
            ))
            .id();
        (app, ring, charge)
    }

    fn step(app: &mut App, phase: ShutterPhase) {
        *app.world_mut()
            .resource_mut::<GatePortalPhases>()
            .phase_mut(ZONE) = phase;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();
    }

    #[test]
    fn a_lit_glyph_rebinds_on_the_same_entity() {
        #[cfg(feature = "card_view")]
        use crate::rendering::card_view::{CardViewMode, CardViewSettings};
        use ambition_sprite_sheet::character::sheets::try_load_spec_for_target_scaled;
        use ambition_sprite_sheet::character::CharacterSpritePage;
        use ambition_sprite_sheet::game_assets::GameAssets;

        let content = ambition_sprite_sheet::test_support::shared_sprites();
        let (mut app, ring, _) = app_with_a_ring(&content);
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<TextureAtlasLayout>>()
            .init_resource::<GameAssets>()
            .insert_resource(GateRingOverlays {
                by_ring: [(ZONE.to_owned(), vec![RingOverlay { row: "lit".into(), at: 0.3 }])].into(),
            })
            .add_systems(Update, sync_ring_lit_glyphs);
        #[cfg(feature = "card_view")]
        app.insert_resource(CardViewSettings::for_game(CardViewMode::SideOn));

        let target = ring_glyphs_kind(RING_SHEET).unwrap();
        let mut art = ring_asset(&content);
        art.spec = try_load_spec_for_target(&content, &target, &SheetTuning::default()).unwrap();
        let mut glyph = None;
        for tier in [ambition_persistence::settings::TextureResolutionScale::Full,
                     ambition_persistence::settings::TextureResolutionScale::Half] {
            if tier == ambition_persistence::settings::TextureResolutionScale::Half {
                art.spec = try_load_spec_for_target_scaled(
                    &content, &target, &SheetTuning::default(), ambition_sprite_sheet::character::TextureResolutionScale::Half,
                ).unwrap();
            }
            art.resolved_tier = tier;
            art.texture = app.world().resource::<Assets<Image>>().reserve_handle();
            art.layout = app.world().resource::<Assets<TextureAtlasLayout>>().reserve_handle();
            art.pages = vec![CharacterSpritePage { texture: art.texture.clone(), layout: art.layout.clone() }];
            app.world_mut().resource_mut::<GameAssets>().characters.props.insert(target.clone(), art.clone());
            app.update();

            let world = app.world();
            let children = world.get::<Children>(ring).unwrap();
            assert_eq!(children.len(), 1);
            let entity = children[0];
            assert_eq!(*glyph.get_or_insert(entity), entity);
            #[cfg(not(feature = "card_view"))]
            assert_eq!(world.get::<Sprite>(entity).unwrap().image, art.texture);
            #[cfg(feature = "card_view")]
            {
                assert!(world.get::<Sprite>(entity).is_none());
                assert_eq!(world.get::<PreparedSpriteFrame>(entity).unwrap().raster.image, art.texture);
            }
            let animator = world.get::<CharacterAnimator>(entity).unwrap();
            assert_eq!(animator.drawn_row().and_then(|row| animator.spec.row_name(row)), Some("lit"));
        }
        #[cfg(feature = "card_view")]
        {
            app.insert_resource(CardViewSettings::for_game(CardViewMode::Plane));
            app.update();
            let world = app.world();
            let entity = glyph.unwrap();
            assert_eq!(world.get::<Children>(ring).unwrap()[0], entity);
            assert_eq!(world.get::<Sprite>(entity).unwrap().image, art.texture);
        }
    }

    fn drawn(app: &App, ring: Entity) -> (usize, Quat) {
        let world = app.world();
        let index = world
            .get::<Sprite>(ring)
            .and_then(|sprite| sprite.texture_atlas.as_ref())
            .map_or(usize::MAX, |atlas| atlas.index);
        (index, world.get::<Transform>(ring).unwrap().rotation)
    }

    /// One opening runs the charge exactly once, in step with the phase,
    /// and the sprite (the ring in its base) never rotates.
    #[test]
    fn the_ring_charges_once_per_opening_and_never_turns() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let (mut app, ring, charge) = app_with_a_ring(&sprite_content);
        for (progress, frame) in [(0.0, 0), (0.25, 7), (0.5, 15), (0.95, 28)] {
            step(
                &mut app,
                ShutterPhase::Opening {
                    elapsed: progress * ambition_platformer2d_world::rooms::GATE_PORTAL_TIMES.open_s,
                },
            );
            let (index, rotation) = drawn(&app, ring);
            assert_eq!(index, charge[frame], "opening at {progress}: charge frame {frame}");
            assert_eq!(rotation, Quat::IDENTITY, "the sprite turned at {progress}");
        }
        step(&mut app, ShutterPhase::Open);
        let (index, rotation) = drawn(&app, ring);
        assert!(!charge.contains(&index), "an open portal's ring is back on its idle row");
        assert_eq!(rotation, Quat::IDENTITY);
    }

    /// The membrane spawns on `opening` frame 0, which the packed sheet trims to
    /// a 1 px point. Once the portal is open, the quad is the size of the frame
    /// it draws, not the point it was spawned on.
    #[test]
    fn an_open_membrane_is_drawn_at_its_own_frames_size() {

    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let mut asset = ring_asset(&sprite_content);
        asset.spec = try_load_spec_for_target(&sprite_content, "interdimensional_gate_portal", &SheetTuning::default())
            .expect("the shipped portal sheet is baked");
        let collision = Vec2::splat(96.0);
        let (sprite, anchor, animator) = crate::rendering::world::prop_sprite_bundle(
            Default::default(),
            [false; 2],
            &asset,
            collision,
        );
        let spawned = sprite.custom_size.expect("a packed sheet sizes its quad");
        let mut app = App::new();
        app.init_resource::<Time>();
        app.init_resource::<ambition_time::ClockState>();
        let mut portals = GatePortalRegistry::default();
        portals
            .try_register(ZONE, "gate_switch", "gate_portal", RING)
            .expect("one portal registers");
        app.insert_resource(portals);
        app.init_resource::<GatePortalPhases>();
        app.add_systems(Update, sync_portal_sprite_animation);
        #[cfg(feature = "card_view")]
        app.insert_resource(crate::rendering::card_view::CardViewSettings::for_game(
            crate::rendering::card_view::CardViewMode::SideOn,
        ));
        let membrane = app
            .world_mut()
            .spawn((
                PropVisual {
                    id: "membrane".into(),
                    kind: "interdimensional_gate_portal".into(),
                    name: "gate_portal".into(),
                    size: collision,
                    draw: Default::default(),
                    flip_x: false,
                    flip_y: false,
                },
                Transform::default(),
                sprite,
                anchor,
                animator,
            ))
            .id();
        #[cfg(feature = "card_view")]
        {
            step(&mut app, ShutterPhase::Opening { elapsed: 0.0 });
            app.world_mut().entity_mut(membrane).remove::<(Sprite, bevy::sprite::Anchor)>();
        }
        step(&mut app, ShutterPhase::Open);
        let world = app.world();
        #[cfg(not(feature = "card_view"))]
        let sprite = world.get::<Sprite>(membrane).unwrap();
        #[cfg(feature = "card_view")]
        let sprite = &world.get::<PreparedSpriteFrame>(membrane).unwrap().raster;
        let drawn = sprite.custom_size.unwrap();
        let (frame_size, _) = world
            .get::<CharacterAnimator>(membrane)
            .unwrap()
            .current_render()
            .expect("the portal sheet is trimmed");
        assert_eq!(drawn, frame_size, "the quad follows the drawn frame");
        // The spawn frame (the opening's first) trims to its own ink, so the
        // open membrane's quad is not the one it spawned with.
        assert_ne!(drawn, spawned, "the open membrane is drawn in the spawn frame's quad {spawned}");
    }
}
