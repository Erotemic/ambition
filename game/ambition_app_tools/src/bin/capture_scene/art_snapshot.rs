//! Read-only evidence of the bodies and presentations present at the shutter.

#[path = "draw_order.rs"]
mod draw_order;

use ambition_platformer2d as engine;
use bevy::prelude::*;
use serde_json::json;

pub fn snapshot(world: &World) -> serde_json::Value {
    let sprite_content = world.resource::<ambition_platformer2d::sprite_sheet::SpriteContent>().clone();
    use engine::characters::actor::{BodyHealth, CharacterForm};
    use engine::platformer::camera_layers::MainCamera;
    use engine::render::rendering::planar_mesh::PlanarMeshSource;
    use engine::platformer::lifecycle::{live_room_of, sole_live_room_entity, InRoomInstance, LiveRoomInstance};
    use engine::sprite_sheet::character::CharacterAnimator;
    use engine::render::rendering::actors::{BoundActorArt, BoundSpriteQuality, PlayerSpriteCharacter};
    use engine::render::rendering::card_view::{CardViewCamera, FlatCardMaterial, SpatialBackdrop, SpatialPortalCamera};
    use engine::render::rendering::{ParallaxLayerVisual, ParallaxPanel, SceneryLayout};
    use engine::render::rendering::cast_bubble::CastBubbleDisc;
    use engine::render::rendering::{IgnitionDraw, IgnitionProjection};
    use engine::render::rendering::actors::rigged::{PartSetDraws, PartSetRequest};
    let sole_room = sole_live_room_entity(world).and_then(|room| world.get::<LiveRoomInstance>(room)).copied();
    let carry_load = world.get_resource::<engine::portal_presentation::PortalCarryAtlas>().map(|atlas| json!({
        "families":atlas.load.families,"texture_bytes":atlas.load.texture_bytes,
        "reduced_resolution":atlas.load.reduced_resolution,"material_proxies":atlas.load.material_proxies,
        "budget_bytes":atlas.budget.max_texture_bytes,
    }));
    let mut bodies = Vec::new();
    let mut visuals = Vec::new();
    let mut views = Vec::new();
    let mut draw_orders = Vec::new();
    let mut gameplay_outputs = Vec::new();
    let mut portal_outputs = Vec::new();
    let mut backdrop_panels = Vec::new();
    let mut backdrop_cards = Vec::new();
    let mut visible_cast_bubbles = 0;
    let mut material_parts = Vec::new();
    let mut strikes = Vec::new();
    let mut items = Vec::new();
    let mut portal_drawables = Vec::new();
    let mut portal_transits = Vec::new();
    let mut planar_mesh_sources = Vec::new();
    let mut apertures = Vec::new();
    let mut ignition_draws = Vec::new();
    let life_book = world.get_resource::<engine::lives::life::LifeBook>();
    for entity in world.iter_entities() {
        if let Some(camera) = entity.get::<Camera>() {
            if let Some(report) = draw_order::inspect(world, entity, camera) {
                draw_orders.push(report);
            }
            let renderer = if entity.contains::<CardViewCamera>() {
                Some("card")
            } else {
                entity.contains::<MainCamera>().then_some("plane")
            };
            if let Some(renderer) = renderer {
                let projection = entity.get::<Projection>().map(|projection| match projection {
                    Projection::Orthographic(lens) => json!({
                        "kind": "orthographic", "scale": lens.scale,
                        "area": [lens.area.min.to_array(), lens.area.max.to_array()],
                        "near": lens.near, "far": lens.far,
                    }),
                    Projection::Perspective(lens) => json!({
                        "kind": "perspective", "fov_radians": lens.fov,
                        "aspect": lens.aspect_ratio, "near": lens.near, "far": lens.far,
                    }),
                    Projection::Custom(_) => json!({"kind": "custom"}),
                });
                gameplay_outputs.push(json!({
                    "renderer": renderer,
                    "active": camera.is_active,
                    "target_size": camera.physical_target_size().map(|size| size.to_array()),
                    "viewport_size": camera.physical_viewport_size().map(|size| size.to_array()),
                    "position": entity.get::<Transform>().map(|position| position.translation.to_array()),
                    "rotation": entity.get::<Transform>().map(|position| position.rotation.to_array()),
                    "projection": projection,
                }));
            }
            if entity.contains::<SpatialPortalCamera>() || entity.contains::<engine::portal_presentation::PortalViewRig>() {
                let image = match entity.get::<bevy::camera::RenderTarget>() {
                    Some(bevy::camera::RenderTarget::Image(target)) => Some(&target.handle),
                    _ => None,
                };
                portal_outputs.push(json!({
                    "renderer": if entity.contains::<SpatialPortalCamera>() { "card" } else { "plane" },
                    "active": camera.is_active,
                    "target_size": camera.physical_target_size().map(|size| size.to_array()),
                    "target_image": image.map(|handle| format!("{:?}", handle.id())),
                    "image_size": image.and_then(|handle| world.get_resource::<Assets<Image>>()?.get(handle))
                        .map(|image| image.size().to_array()),
                    "position": entity.get::<Transform>().map(|position| position.translation.to_array()),
                    "window": entity.get::<engine::portal_presentation::PortalViewRig>()
                        .and_then(|rig| window_snapshot(world, rig)),
                }));
            }
        }
        if let (Some(panel), Some(layer), Some(place)) = (
            entity.get::<ParallaxPanel>(), entity.get::<ParallaxLayerVisual>(), entity.get::<Transform>(),
        ) {
            let (size, texels) = panel.geometry();
            let layout = entity.get::<SceneryLayout>().map(|layout| match layout {
                SceneryLayout::Finite { room, depth, .. } => json!({
                    "kind": "finite", "center": room.center().to_array(),
                    "extent": room.size().to_array(), "depth": depth,
                    "uv": [[0., 0.], [1., 1.]],
                }),
                SceneryLayout::Repeat { units_per_texel, depth } => json!({
                    "kind": "repeat", "texture_origin": [0., 0.],
                    "units_per_texel": units_per_texel, "depth": depth,
                }),
            }).unwrap_or_else(|| json!({"kind": "view_relative"}));
            backdrop_panels.push(json!({
                "entity": format!("{:?}", entity.id()),
                "image": panel.image.path().map(ToString::to_string),
                "room": entity.get::<InRoomInstance>().map(|room| format!("{:?}", room.0)),
                "position": place.translation.to_array(),
                "factor": layer.factor.to_array(),
                "order": layer.z,
                "scenery": layout,
                "size": size.map(|size| size.to_array()),
                "texels": texels.map(|r| [r.min.to_array(), r.max.to_array()]),
                "shown": entity.get::<Visibility>() != Some(&Visibility::Hidden),
            }));
        }
        if let (true, Some(place)) = (entity.contains::<SpatialBackdrop>(), entity.get::<Transform>()) {
            let material = entity.get::<MeshMaterial3d<FlatCardMaterial>>().and_then(|handle| {
                world.get_resource::<Assets<FlatCardMaterial>>()?.get(&handle.0)
            });
            backdrop_cards.push(json!({
                "entity": format!("{:?}", entity.id()),
                "image": material.and_then(|m| m.base_color_texture.as_ref()?.path()).map(ToString::to_string),
                "position": place.translation.to_array(),
                "size": place.scale.truncate().to_array(),
                "uv_offset": material.map(|m| m.uv_transform.translation.to_array()),
                "uv_scale": material.map(|m| [m.uv_transform.matrix2.x_axis.x, m.uv_transform.matrix2.y_axis.y]),
                "shown": entity.get::<Visibility>() != Some(&Visibility::Hidden),
            }));
        }
        if entity.contains::<CastBubbleDisc>() && entity.get::<Visibility>() == Some(&Visibility::Visible) {
            visible_cast_bubbles += 1;
        }
        if let Some(draw) = entity.get::<IgnitionDraw>() {
            use engine::platformer::lifecycle::PresentationOf;
            ignition_draws.push(json!({
                "entity": format!("{:?}", entity.id()),
                "body": entity.get::<PresentationOf>().map(|owner| format!("{:?}", owner.0)),
                "sample": format!("{:?}", draw.sample),
                "intensity": draw.intensity,
                "alpha_steps": draw.alpha_steps,
                "shown": entity.get::<Visibility>() != Some(&Visibility::Hidden),
                "size": entity.get::<Transform>().map(|transform| transform.scale.truncate().abs().to_array()),
            }));
        }
        if entity.contains::<PlanarMeshSource>() {
            let transform = entity.get::<Transform>();
            planar_mesh_sources.push(json!({
                "entity": format!("{:?}", entity.id()),
                "name": entity.get::<Name>().map(Name::as_str),
                "visibility": entity.get::<Visibility>().map(|value| format!("{value:?}")),
                "plane_bound": entity.contains::<Mesh2d>(),
                "view_visible": entity.get::<ViewVisibility>().map(|value| value.get()),
                "translation": transform.map(|value| value.translation.to_array()),
                "rotation": transform.map(|value| value.rotation.to_array()),
                "scale": transform.map(|value| value.scale.to_array()),
            }));
        }
        if let Some(portal) = entity.get::<engine::portal::PlacedPortal>() {
            apertures.push(json!({"channel":portal.channel.name(), "position":portal.pos.to_array(),
                "normal":portal.normal.to_array(), "half_length":portal.half_length,
                "half_thickness":portal.half_thickness,
                "holder":entity.get::<engine::portal::extension::HeldPortalOf>().map(|holder| {
                    let id = world.get::<engine::observation::SimId>(holder.0).map(|id| id.as_str());
                    json!({"entity":format!("{:?}",holder.0),"stable_id":id})
                }),
                "room":entity.get::<engine::platformer::lifecycle::InRoomInstance>().map(|room|format!("{:?}",room.0))}));
        }
        if let Some(transit) = entity.get::<engine::portal::PortalTransit>() {
            let pin = entity.get::<engine::sprite_sheet::character::PinnedRow>();
            portal_transits.push(json!({
                "entity": format!("{:?}", entity.id()),
                "stable_id": entity.get::<engine::observation::SimId>().map(|id| id.as_str()),
                "straddling": transit.straddling.name(), "crossed": transit.crossed,
                "row": pin.map(|row| &row.rows), "row_elapsed": pin.map(|row| row.elapsed),
                "position": entity.get::<engine::engine_core::BodyKinematics>().map(|body| body.pos.to_array()),
                "velocity": entity.get::<engine::engine_core::BodyKinematics>().map(|body| body.vel.to_array()),
            }));
        }
        if let (Some(item), Some(body), Some(custody)) = (
            entity.get::<engine::item::GroundItem>(),
            entity.get::<engine::engine_core::BodyKinematics>(),
            entity.get::<engine::item::ItemCustody>(),
        ) {
            items.push(json!({"entity": format!("{:?}", entity.id()),
                "item_id": item.spec.id, "custody": format!("{custody:?}"),
                "position": body.pos.to_array(), "canonical_size": body.canonical_size.to_array(),
                "scale": body.material.scale(), "orthogonal": body.material.orthogonal().to_cols_array(),
                "stored": entity.contains::<engine::engine_core::BodyInStorage>()}));
        }
        if let Some(view) = entity.get::<engine::sim_view::camera_snapshot::CameraViewState>() {
            let frame = entity.get::<engine::sim_view::camera_snapshot::ResolvedCameraSnapshot>()
                .and_then(|resolved| resolved.frame());
            views.push(json!({
                "center": [view.center_world.x, view.center_world.y],
                "visible_size": [view.visible_view.x, view.visible_view.y],
                "zoom": view.zoom_multiplier, "zone": view.active_camera_zone,
                "follow": frame.map(|frame| [frame.follow_world.x, frame.follow_world.y]),
                "room": frame.map(|frame| format!("{:?}", frame.room)),
            }));
        }
        if let Some(geometry) = world.get_resource::<engine::platformer::body::geometry::BodyGeometry>() {
            let room = entity.get::<engine::platformer::lifecycle::InRoomInstance>().map(|room| room.0);
            if let Some(body) = entity.get::<engine::engine_core::BodyKinematics>()
                .filter(|_| !entity.contains::<engine::engine_core::BodyInStorage>()) {
                let partition = match (body.canonical_material(), body.material_map()) {
                    (Ok(domain), Ok(to_world)) => partition_snapshot(geometry.body_pieces(
                        engine::engine_core::frame::thread::MaterialPrimitive { domain: &domain, to_world }, entity.id(), room)),
                    (domain, material) => json!({"numeric_error": format!("{domain:?} {material:?}")}),
                };
                material_parts.push(json!({"entity": format!("{:?}", entity.id()),
                    "stable_id": entity.get::<engine::observation::SimId>().map(|id| id.as_str()),
                    "position": body.pos.to_array(), "partition": partition}));
            }
            if let Some(hit) = entity.get::<engine::combat::strike::Hitbox>() {
                let owner = world.get_entity(hit.owner).ok();
                let room = owner.as_ref().and_then(|owner| owner.get::<engine::platformer::lifecycle::InRoomInstance>()).map(|room| room.0);
                strikes.push(json!({"entity": format!("{:?}", entity.id()), "owner": format!("{:?}", hit.owner),
                    "damage": hit.damage, "partition": partition_snapshot(engine::combat::hitbox::strike_pieces(
                        Some(geometry), hit, world.get::<engine::engine_core::BodyKinematics>(hit.owner), room))}));
            }
        }
        if entity.contains::<Sprite>()
            || entity.contains::<engine::platformer::camera_layers::MainCamera>()
            || entity.contains::<engine::portal_presentation::PortalSceneBody>()
            || entity.contains::<engine::portal_presentation::PortalBodyPiece>()
            || entity.contains::<engine::portal_presentation::PortalCarried>()
            || entity.contains::<engine::portal_presentation::PortalCarryCamera>()
            || entity.contains::<engine::render::rendering::actors::rigged::RiggedPresentationOf>()
            || entity.contains::<engine::render::rendering::actors::rigged::RiggedPartSlot>()
            || entity.contains::<engine::render::rendering::actors::rigged::RiggedImpostorCamera>() {
            portal_drawables.push(json!({"entity": format!("{:?}", entity.id()),
                "name": entity.get::<Name>().map(Name::as_str),
                "body_view": entity.get::<engine::portal_presentation::PortalBodyView>().map(|view| format!("{view:?}")),
                "components": entity.archetype().components().iter().filter_map(|id| world.components().get_info(*id)).map(|info| info.name().to_string()).collect::<Vec<_>>(),
                "parent": entity.get::<ChildOf>().map(|v| format!("{:?}", v.parent())),
                "rigged_body": entity.get::<engine::render::rendering::actors::rigged::RiggedPresentationOf>().map(|v| format!("{:?}", v.0)),
                "rigged_frame": entity.get::<engine::render::rendering::actors::rigged::RiggedPresentation>().and_then(|p| {
                    use engine::characters::actor::Landmark;
                    use engine::render::rendering::actors::rigged::RiggedLocalSample;
                    use engine::sprite_sheet::baked_landmarks::landmark_tracks;
                    let root = entity.get::<engine::render::rendering::actors::rigged::RiggedPresentationOf>()?.0;
                    let animator = world.get::<CharacterAnimator>(root)?;
                    let row = animator.drawn_row().and_then(|slot| animator.spec.row_name(slot))?;
                    let foot_pivots: Option<Vec<_>> = entity.get::<RiggedLocalSample>().and_then(|sample| {
                        let place = sample.feet?;
                        let tracks = p.pages.flipbook.tracks();
                        Some(sample.parts()?.iter().filter_map(|draw| {
                            let track = tracks.get(usize::from(draw.track?))?.as_str();
                            let is_foot = matches!(track, "right_foot" | "left_foot")
                                || [Landmark::FootNear, Landmark::FootFar].into_iter()
                                    .any(|foot| landmark_tracks(foot).contains(&track));
                            is_foot.then(|| {
                                let at = place.transform_point(Vec3::new(draw.at.x, -draw.at.y, 0.0));
                                json!({"track": track, "at_in_body": [at.x, at.y]})
                            })
                        }).collect())
                    });
                    Some(json!({"impostor":format!("{:?}",p.impostor),"row":row,"frame":animator.frame,
                        "opacity":p.pages.flipbook.frame_opacity(row,animator.frame),
                        "foot_pivots":foot_pivots,
                        "shown":p.atlas_draw_stamp().map(|(at, generation)| format!("{at:?} {generation}"))}))
                }),
                "target": entity.get::<bevy::camera::RenderTarget>().map(|v| format!("{v:?}")),
                "target_image": entity.get::<bevy::camera::RenderTarget>().and_then(|target| {
                    let bevy::camera::RenderTarget::Image(target) = target else { return None; };
                    let image = world.get_resource::<Assets<Image>>()?.get(&target.handle)?;
                    Some(json!({"size":[image.texture_descriptor.size.width,image.texture_descriptor.size.height],
                        "format":format!("{:?}", image.texture_descriptor.format),
                        "render_attachment":image.texture_descriptor.usage.contains(bevy::render::render_resource::TextureUsages::RENDER_ATTACHMENT)}))
                }),
                "visibility": entity.get::<Visibility>().map(|v| format!("{v:?}")),
                "inherited_visibility": entity.get::<InheritedVisibility>().map(|v| v.get()),
                "view_visibility": entity.get::<ViewVisibility>().map(|v| v.get()),
                "sprite_class": entity.get::<bevy::camera::visibility::VisibilityClass>().map(|v| v.0.contains(&std::any::TypeId::of::<Sprite>())),
                "aabb": entity.get::<bevy::camera::primitives::Aabb>().map(|v| format!("{v:?}")),
                "global_transform": entity.get::<GlobalTransform>().map(|v| format!("{v:?}")),
                "sprite_color": entity.get::<Sprite>().map(|v| format!("{:?}", v.color)),
                "sprite": entity.get::<Sprite>().map(|v| format!("{v:?}")),
                "anchor": entity.get::<bevy::sprite::Anchor>().map(|v| format!("{v:?}")),
                "atlas_rect": entity.get::<Sprite>().and_then(|sprite| sprite.texture_atlas.as_ref())
                    .and_then(|atlas| world.get_resource::<Assets<TextureAtlasLayout>>()?.get(&atlas.layout)?.textures.get(atlas.index))
                    .map(|rect| format!("{rect:?}")),
                "visible_entities": entity.get::<bevy::camera::visibility::VisibleEntities>().map(|v| v.entities.values().flatten().map(|e| format!("{e:?}")).collect::<Vec<_>>()),
                "layers": entity.get::<bevy::camera::visibility::RenderLayers>().map(|v| v.iter().collect::<Vec<_>>()),
                "transform": entity.get::<Transform>().map(|v| format!("{v:?}")),
                "image": entity.get::<Sprite>().map(|v| format!("{:?}", v.image)),
                "sprite_size": entity.get::<Sprite>().and_then(|v| v.custom_size.map(|v| v.to_array())),
                "clip_material": entity.get::<bevy::sprite_render::MeshMaterial2d<engine::portal_presentation::PortalClipMaterial>>()
                    .and_then(|handle| world.get_resource::<Assets<engine::portal_presentation::PortalClipMaterial>>()?.get(&handle.0))
                    .map(|material| format!("{material:?}")),
                "mesh_positions": entity.get::<Mesh2d>().and_then(|handle| world.get_resource::<Assets<Mesh>>()?.get(&handle.0))
                    .and_then(|mesh| mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()).map(|positions| format!("{positions:?}")),
                "camera": entity.get::<Camera>().map(|camera| json!({"active":camera.is_active,"order":camera.order})),
            }));
        }
        if let Some(worn) = entity.get::<CharacterForm>() {
            bodies.push(json!({"character_id": worn.id(),
                "stable_id": entity.get::<engine::observation::SimId>().map(|id| id.as_str()),
                "routine": entity.get::<engine::lives::life::Life>().map(|life| json!({
                    "domain": life.domain,
                    "planned_in": life.planned_in,
                    "doing": life.doing,
                    "step": life.task(),
                    "claim": life.claim,
                    "stopped": life.stopped,
                    "replanned_because": life.because,
                    "facts": life.facts,
                    "rejected_with_these_facts": life_book
                        .and_then(|book| book.domains.get(&life.domain))
                        .map(|domain| domain.rejected_choices(&life.facts)),
                })),
                "match_seat": entity.get::<engine::actor::MatchSeat>().map(|seat| seat.0),
                "session": entity.get::<engine::platformer::lifecycle::SessionScopedEntity>().map(|scope| scope.0.0),
                "feature_id": entity.get::<engine::combat::components::FeatureId>().map(|id| &id.0),
                "limb": entity.get::<engine::characters::actor::Limb>().map(|limb| json!({
                    "owner":format!("{:?}",limb.of), "slot":limb.slot.as_str(),
                    "owner_id":world.get::<engine::observation::SimId>(limb.of).map(|id|id.as_str()),
                })),
                "alive": entity.get::<BodyHealth>().map(|health| health.alive()),
                "death": entity.get::<engine::combat::components::DeathBeat>().map(|beat| format!("{beat:?}")),
                "position": entity.get::<engine::engine_core::BodyKinematics>().map(|body| [body.pos.x, body.pos.y]),
                "facing": entity.get::<engine::engine_core::BodyKinematics>().map(|body| body.facing),
                "reaction": entity.get::<engine::engine_core::BodyMotionFacts>().map(|facts| json!({
                    "tumbling": facts.tumbling,
                    "launched": facts.launched.map(|direction| format!("{direction:?}")),
                    "getup": facts.getup.map(|getup| format!("{:?}", getup.kind)),
                    "head_contact": entity.get::<engine::engine_core::BodyGroundState>().map(|ground| ground.head_contact),
                })),
                "material": entity.get::<engine::engine_core::BodyKinematics>().map(|body| json!({
                    "scale": body.material.scale(),
                    "orthogonal": body.material.orthogonal().to_cols_array(),
                    "canonical_size": body.canonical_size.to_array(),
                    "velocity": body.vel.to_array(),
                })),
            }));
        }
        if let Some(animator) = entity.get::<CharacterAnimator>() {
            let quality = entity.get::<BoundSpriteQuality>();
            let character = entity.get::<BoundActorArt>().map(|art| art.0.as_str())
                .or_else(|| entity.get::<PlayerSpriteCharacter>().map(|art| art.id.as_str()));
            let row = animator.drawn_row().and_then(|slot| animator.spec.row_name(slot));
            let feature = entity.get::<engine::render::rendering::FeatureVisual>();
            let room = live_room_of(entity.get::<InRoomInstance>(), entity.get::<LiveRoomInstance>()).or(sole_room);
            let actor = feature.and_then(|feature| world.get_resource::<engine::sim_view::ActorAnimIndex>()?.get_in(&feature.id, room));
            let body_pose = entity.get::<engine::sim_view::BodyPoseView>();
            let requested = body_pose.map(|pose| pose.anim).or_else(|| actor.map(|frame| frame.anim));
            let clip = body_pose.and_then(|pose| pose.clip.as_ref()).or_else(|| actor.and_then(|frame| frame.clip.as_ref()));
            let part_reads = entity.get::<PartSetRequest>().map(|requests| {
                let draws = entity.get::<PartSetDraws>();
                requests.readers().map(|reader| {
                    let parts = draws.map_or(&[][..], |draws| draws.parts(reader));
                    json!({"reader": reader, "tracks": requests.tracks_of(reader),
                        "parts": parts.iter().map(|part| {
                            let page = world.get_resource::<Assets<Image>>().and_then(|images| images.get(&part.image));
                            json!({"page_texels": page.map(|image| image.size().to_array()),
                                "rect": [part.rect.min.to_array(), part.rect.max.to_array()],
                                "rotation": part.local.rotation.to_array(), "scale": part.local.scale.to_array()})
                        }).collect::<Vec<_>>()})
                }).collect::<Vec<_>>()
            });
            visuals.push(json!({"character_id": character, "target": animator.spec.target(),
                "manifest_fingerprint": engine::sprite_sheet::inspection::fingerprint(&animator.spec),
                "sheet_key": engine::sprite_sheet::inspection::sheet_key(&animator.spec),
                "stable_id": entity.get::<engine::observation::SimId>().map(|id| id.as_str()),
                "session": entity.get::<engine::platformer::lifecycle::SessionScopedEntity>().map(|scope| scope.0.0),
                "feature_id": entity.get::<engine::render::rendering::FeatureVisual>().map(|feature| &feature.id),
                "presented_facing": body_pose.map(|pose| pose.facing),
                "sprite_flip_x": entity.get::<Sprite>().map(|sprite| sprite.flip_x),
                "requested_pose": requested.map(|pose| format!("{pose:?}")),
                "animator_pose": format!("{:?}", animator.current),
                "resolved_row": row, "frame": animator.frame, "held": animator.clip_held,
                "quality_tier": quality.map(|q| format!("{:?}", q.scale)),
                "realization": quality.map(|q| format!("{:?}", q.realization)),
                "requested_clip": clip.map(|clip| format!("{clip:?}")),
                "part_reads": part_reads,
            }));
        }
    }
    material_parts.sort_by_key(|row| row.to_string());
    items.sort_by_key(|row| row.to_string());
    apertures.sort_by_key(|row| row.to_string());
    strikes.sort_by_key(|row| row.to_string());
    bodies.sort_by_key(|row| row.to_string());
    visuals.sort_by_key(|row| row.to_string());
    views.sort_by_key(|row| row.to_string());
    gameplay_outputs.sort_by_key(|row| row.to_string());
    portal_outputs.sort_by_key(|row| row.to_string());
    portal_transits.sort_by_key(|row| row.to_string());
    backdrop_panels.sort_by_key(|row| row.to_string());
    backdrop_cards.sort_by_key(|row| row.to_string());
    planar_mesh_sources.sort_by_key(|row| row.to_string());
    let music = world.get_resource::<engine::audio::music::MusicDirectorState>().map(|director| json!({
        "mode": format!("{:?}", director.mode), "cue": director.active_cue_id,
        "base_track": world.get_resource::<engine::audio::library::MusicPlaybackState>().map(|state| state.active_track()),
        "state": director.current_state_id, "section": director.current_section_id,
        "position_seconds": director.position_seconds,
        "intent": world.get_resource::<engine::audio::music::MusicIntent>().map(|intent| json!({
            "goal": format!("{:?}", intent.goal), "revision": intent.revision,
        })),
    }));
    let content = world.get_resource::<ambition_content::pack::SelectedContentPack>()
        .map(|pack| pack.0.fingerprint.hex());
    let rewind = world.get_resource::<engine::rollback::RollbackExecutionStats>().map(|stats| {
        let distance = match world.get_resource::<engine::rollback::RollbackSessionOwnership>() {
            Some(engine::rollback::RollbackSessionOwnership::LocalSyncTest { settings, .. }) => Some(settings.check_distance),
            _ => None,
        };
        json!({"check_distance": distance, "loads": stats.load_runs, "advances": stats.advance_runs,
            "sessions_installed": stats.sessions_installed})
    });
    let journeys = world
        .get_resource::<engine::actors::body::journey::Journeys>()
        .map(|journeys| {
            journeys.records.iter().map(|(id, journey)| json!({
                "occurrence": id.as_str(),
                "destination_room": journey.room,
                "destination": journey.place,
                "leg": journey.dormant.as_ref().map(|leg| json!({
                    "room": leg.room,
                    "crossing": leg.hop,
                    "position": leg.at().to_array(),
                    "walked_ticks": leg.walked,
                    "estimated_ticks": leg.ticks,
                    "waiting": leg.waiting,
                })),
            })).collect::<Vec<_>>()
        });
    json!({"schema": "ambition.art_runtime.v1", "tick": world.get_resource::<engine::time::SimTick>().map(|tick| tick.get()),
        "build": {"package": env!("CARGO_PKG_NAME"), "version": env!("CARGO_PKG_VERSION"), "revision": option_env!("AMBITION_BUILD_COMMIT")},
        "content_fingerprint": content,
        "rollback": rewind,
        "sheet_generation": engine::sprite_sheet::baked_sheet_rons::current(&sprite_content).id(),
        "draw_order": draw_orders,
        "portal_carry_load":carry_load,
        "visual_quality": world.get_resource::<engine::render::quality::ResolvedVisualQuality>().map(|quality| quality.profile.label()),
        "gameplay_outputs": gameplay_outputs, "visible_cast_bubbles": visible_cast_bubbles,
        "portal_outputs": portal_outputs,
        "portal_transits": portal_transits,
        "backdrop_panels": backdrop_panels, "backdrop_cards": backdrop_cards,
        "planar_mesh_sources": planar_mesh_sources,
        "ignition_draws": ignition_draws,
        "ignition_winners": world.get_resource::<IgnitionProjection>().map(|projection| {
            let mut rows = projection.iter().map(|(body, wanted)| json!({
                "body": format!("{body:?}"),
                "look": wanted.name,
                "producer": wanted.source.producer,
                "key": wanted.source.key,
                "intensity": wanted.intent.intensity,
                "regions": format!("{:?}", wanted.regions),
            })).collect::<Vec<_>>();
            rows.sort_by_key(|row| row.to_string());
            rows
        }).unwrap_or_default(),
        "apertures":apertures,
        "bodies": bodies, "journeys": journeys, "items": items, "visuals": visuals, "views": views, "music": music, "material_parts": material_parts, "strikes": strikes, "portal_drawables": portal_drawables})
}

fn window_snapshot(world: &World, rig: &engine::portal_presentation::PortalViewRig) -> Option<serde_json::Value> {
    use bevy::mesh::VertexAttributeValues;
    use engine::portal_presentation::{PortalClipMaterial, PortalWindowMesh};
    let draw = world.get::<PortalWindowMesh>(rig.window())?;
    let mesh = world.get_resource::<Assets<Mesh>>()?.get(&draw.mesh)?;
    let place = world.get::<GlobalTransform>(rig.window())?;
    let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION)? {
        VertexAttributeValues::Float32x3(positions) => positions,
        _ => return None,
    };
    let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(uv)) => Some(uv),
        _ => None,
    };
    let material = world.get_resource::<Assets<PortalClipMaterial>>()?.get(&draw.material)?;
    Some(json!({
        "channel": rig.channel().name(),
        "observer": rig.observer().map(|entity| format!("{entity:?}")),
        "polygon_render": positions.iter().map(|p| place.transform_point(Vec3::from_array(*p)).to_array()).collect::<Vec<_>>(),
        "capture_uv": uv,
        "tint_linear": material.tint.to_array(),
        "sample_plane_uv": material.sample_plane.to_array(),
        "exit_plane_render": rig.exit_plane().to_array(),
    }))
}

fn partition_snapshot(partition: engine::engine_core::frame::thread::Partition) -> serde_json::Value {
    match partition {
        Ok(parts) => json!({"parts": parts.iter().map(|piece| {
            let map = piece.transform();
            json!({"path": piece.path, "scale": map.scale(), "reflected": map.reflected(),
                "source": format!("{:?}", piece.source()),
                "source_region": piece.source_region().map(|points| points.iter().map(|p| p.to_array()).collect::<Vec<_>>()),
                "region": piece.region().map(|points| points.iter().map(|p| p.to_array()).collect::<Vec<_>>())})
        }).collect::<Vec<_>>()}),
        Err(refusal) => json!({"refusal": format!("{:?}", refusal.reason), "path": refusal.path, "link": refusal.link}),
    }
}
