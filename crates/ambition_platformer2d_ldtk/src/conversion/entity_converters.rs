//! The engine's standard LDtk entity converters, registered in
//! `standard_converters()`. One `convert_*` per LDtk entity type, all with the
//! [`LdtkEntityConverter`] signature, so engine and content converters are the
//! same to the registry. Helpers and `RoomEmission` are in the parent
//! (`super::*`).

use super::*;
use ambition_entity_catalog::placements::{HazardSpec, PlacementSchema};

/// `PlayerStart` — the area's spawn point (box center).
pub(super) fn convert_player_start(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    Ok(RoomEmission::spawn(ctx.min + ctx.size * 0.5))
}

fn placement_presence(entity: &LdtkEntityInstance) -> Result<Option<ambition_platformer2d_world::placements::PresenceCondition>, String> {
    field_text(entity, "present_when")
        .map(|text| ambition_platformer2d_world::placements::PresenceCondition::parse(&text))
        .transpose()
        .map_err(|error| format!("{} `present_when`: {error}", entity.identifier))
}

/// Surface-shaped identifiers (`Solid`, `OneWayPlatform`, `BlinkWall`,
/// `HazardBlock`, `PogoOrb`, `ReboundPad`, `BreakablePlatform`,
/// `BreakablePogoOrb`) all share one typed parse → compile pipeline, so
/// collision/contact systems consume a single runtime IR.
///
/// `color` (`#RRGGBB` or `#RRGGBBAA`) is the colour of this one surface. It
/// wins over the level's `block_color`, so one room can say "this stone, and
/// that wall in another stone". A value that is not a colour is refused.
///
/// `belt_speed` (px/s, positive to the right) makes a `Solid` or a
/// `OneWayPlatform` a conveyor belt (`Block::drag`). Set it to the speed of the
/// belt that is drawn there.
pub(super) fn convert_surface(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let spec = parse_surface_spec(entity, min, size, name.clone())?;
    let compiled = compile_surface(&spec)?;
    let mut emission = RoomEmission::from_compiled(compiled);
    for placement in &mut emission.placements {
        placement.present_when = placement_presence(entity)?;
    }
    if let Some(text) = field_string(entity, "color").map(|text| text.trim().to_string()).filter(|text| !text.is_empty()) {
        let color = parse_block_color(&text)
            .ok_or_else(|| format!("'{name}' authors color `{text}`, which is not a colour (#RRGGBB or #RRGGBBAA)"))?;
        for block in &mut emission.blocks {
            block.art_color = Some(color);
        }
    }
    if let Some(speed) = field_f32(entity, "belt_speed").filter(|speed| *speed != 0.0) {
        if !speed.is_finite() || !matches!(entity.identifier.as_str(), "Solid" | "OneWayPlatform") {
            return Err(format!("'{name}' authors belt_speed {speed}: only a Solid or a OneWayPlatform is a belt, at a finite speed"));
        }
        for block in &mut emission.blocks {
            block.drag.x = speed;
        }
    }
    Ok(emission)
}

/// `StitchedBoundary` is read by its own consumer off the raw `LdtkProject` and
/// never joins the emission stream.
pub(super) fn convert_consumed_elsewhere(_ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    Ok(RoomEmission::ignored())
}

/// An encounter's trigger volume, into the room IR. The encounter loader reads
/// rooms, not the `LdtkProject`, so it does not depend on the LDtk crate.
pub(super) fn convert_encounter_trigger(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, _name, min, size) = ctx.parts();
    Ok(RoomEmission {
        encounter_triggers: vec![ambition_platformer2d_world::rooms::EncounterTriggerSpec {
            // Empty is meaningful: the loader falls back to the area id, which the IR
            // does not have.
            id: field_string(entity, "id").unwrap_or_default(),
            min,
            size,
            camera_zoom: field_f32(entity, "camera_zoom"),
            reward: authored_reward(entity, "EncounterTrigger", &ctx.name)?,
        }],
        ..RoomEmission::default()
    })
}

/// A cutscene's trigger volume, into the room IR. A trigger with no script
/// is refused: it would be a volume that does nothing, silently.
pub(super) fn convert_cutscene_trigger(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let cutscene = field_string(entity, "cutscene")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("CutsceneTrigger '{name}' names no cutscene"))?;
    let after_encounter = field_string(entity, "after_encounter")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    Ok(RoomEmission {
        cutscene_triggers: vec![ambition_platformer2d_world::rooms::CutsceneTriggerSpec {
            cutscene,
            min,
            size,
            after_encounter,
        }],
        ..RoomEmission::default()
    })
}

/// An encounter's lock wall, into the room IR. See
/// [`convert_encounter_trigger`].
pub(super) fn convert_lock_wall(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, _name, min, size) = ctx.parts();
    // Empty and absent both mean "not a gate": `authored_gated_lock_walls`
    // skips a wall without a condition because it belongs to an encounter.
    let gated_by = field_string(entity, "gated_by").map(|value| value.trim().to_string()).filter(|value| !value.is_empty());
    let locks = match field_string(entity, "locks").map(|value| value.trim().to_string()).filter(|value| !value.is_empty()) {
        None => ambition_platformer2d_world::rooms::LockedPassage::Solid,
        // What a wall locks is a gate's to say: an encounter's wall is solid.
        Some(_) if gated_by.is_none() => return Err("a LockWall's `locks` needs `gated_by`: only a gate says what it locks".into()),
        Some(authored) => ambition_platformer2d_world::rooms::LockedPassage::from_authored(&authored)
            .ok_or_else(|| format!("LockWall `locks` is `{authored}`; it is `Solid` or `Climbing`"))?,
    };
    Ok(RoomEmission {
        lock_walls: vec![ambition_platformer2d_world::rooms::EncounterLockWallSpec {
            id: field_string(entity, "id").unwrap_or_default(),
            gated_by,
            locks,
            look: field_string(entity, "look")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            min,
            size,
        }],
        ..RoomEmission::default()
    })
}

pub(super) fn convert_loading_zone(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // An unknown spelling is refused, not defaulted, so a typo does not give a
    // door where the author meant a walk-through. See
    // `LoadingZoneActivation::from_authored`.
    let authored = field_string(entity, "activation").unwrap_or_else(|| "Door".to_string());
    let activation = LoadingZoneActivation::from_authored(&authored).ok_or_else(|| {
        format!(
            "LoadingZone '{name}' has activation '{authored}', which is not one of {:?}",
            LoadingZoneActivation::AUTHORED_SPELLINGS
        )
    })?;
    use ambition_platformer2d_world::rooms::LoadingZonePresentation;
    let presentation = match field_string(entity, "presentation").as_deref() {
        None | Some("Default") => LoadingZonePresentation::Default,
        Some("SceneArt") => LoadingZonePresentation::SceneArt,
        Some("SceneLabel") => LoadingZonePresentation::SceneLabel,
        Some("Continuous") => LoadingZonePresentation::Continuous,
        Some(value) => return Err(format!("LoadingZone '{name}' has unknown presentation '{value}'")),
    };
    let presentation = match field_string(entity, "door_skin").filter(|skin| !skin.trim().is_empty()) {
        Some(skin) if activation == LoadingZoneActivation::Door && presentation == LoadingZonePresentation::SceneLabel => {
            LoadingZonePresentation::SceneDoor { skin: skin.trim().to_owned() }
        }
        Some(_) => return Err(format!("LoadingZone '{name}' requires Door activation and SceneLabel presentation for door_skin")),
        None => presentation,
    };
    Ok(RoomEmission::zone(LoadingZone { presentation,
        id: loading_zone_id(entity),
        name,
        activation,
        aabb: object_aabb(min, size),
    }))
}

pub(super) fn convert_damage_volume(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let offset = ctx.offset;
    let aabb = object_aabb(min, size);
    let mut volume = ambition_platformer2d_world::rooms::HazardVolumeSpec::new(
        field_i32(entity, "damage").unwrap_or(1),
    );
    volume.path_id = field_string(entity, "path_id").and_then(|value| {
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    });
    let inline_motion = parse_optional_path(entity)?.map(|mut path| {
        path.points = offset_points(path.points, offset);
        path
    });
    // The same preparation every path consumer runs, here where the source is
    // known: a path no mover could travel is refused with its field.
    if let Some(path) = &inline_motion {
        ambition_platformer2d_core::PreparedPath::prepare(path)
            .map_err(|fault| format!("hazard `{name}` field `path_points`/`path_speed`: {fault}"))?;
    }
    // Hazards go through the `placements` channel. `HazardSpec` carries only
    // `path_id`, so an inline motion path is lifted to a room-level
    // `KinematicPath` keyed `{iid}__inline_motion` and referenced by `path_id`.
    // `HazardRuntime::new_with_paths` resolves it and sets `volume.motion`, the
    // same result as an inline path.
    let mut kinematic_paths = Vec::new();
    let path_id = if let Some(motion) = inline_motion {
        let synth_id = format!("{}__inline_motion", entity.iid);
        kinematic_paths.push(KinematicPathSpec {
            id: synth_id.clone(),
            name: synth_id.clone(),
            aabb,
            path: motion,
            timetable: false,
        });
        Some(synth_id)
    } else {
        volume.path_id.clone()
    };
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        entity.iid.clone(),
        PlacementSchema::Hazard(HazardSpec {
            damage: volume.damage,
            knockback: volume.knockback,
            kind: volume.kind,
            team: volume.team,
            hitstop_seconds: volume.hitstop_seconds,
            respawn: volume.respawn,
            path_id,
            look: field_string(entity, "look")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            strike: None,
        }),
        aabb,
    );
    record.name = name.clone();
    Ok(RoomEmission {
        placements: vec![record],
        kinematic_paths,
        ..Default::default()
    })
}

/// `SurfaceChain`: a rideable surface polyline (momentum locomotion). Fields:
/// `points` (semicolon `x,y` pairs, level-local, as for KinematicPath) and
/// optional `closed: bool` (a loop; the closing segment is implicit), `fill`,
/// `visual: "none"` (not drawn: the room's art draws it), and `boarding: "up"`
/// (a walker steps onto it from other ground only holding up). One-sided
/// by winding: author floors left→right. The engine validator runs at
/// conversion, so inverted joins, degenerate segments, and self-intersections
/// fail here and not as physics bugs in play.
pub(super) fn convert_surface_chain(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, _min, _size) = ctx.parts();
    let points = offset_points(
        parse_points(&field_string(entity, "points").unwrap_or_default(), false)
            .map_err(|fault| format!("SurfaceChain `{name}` field `points`: {fault}"))?.0,
        ctx.offset,
    );
    let closed = field_bool(entity, "closed").unwrap_or(false);
    let mut chain = if closed {
        ae::SurfaceChain::closed_loop(name, points)
    } else {
        ae::SurfaceChain::open(name, points)
    };
    // `fill`: the chain is the top of the ground, drawn filled beneath.
    chain.filled = field_bool(entity, "fill").unwrap_or(false);
    // `visual: "none"`: the room's art draws it (a stair's steps).
    chain.hidden = field_string(entity, "visual").is_some_and(|visual| visual == "none");
    // `boarding: "up"`: a walking body steps onto it from other ground only
    // while it holds up (a stair beside a street).
    chain.boarding = match field_string(entity, "boarding").as_deref() {
        Some("up") => ae::Boarding::Up,
        _ => ae::Boarding::Auto,
    };
    let problems = chain.validate();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(RoomEmission::chain(chain))
}

/// `SurfaceLoop`: a rideable full loop. **The entity's box is the loop's
/// circle**: its centre is the loop's centre and half its side is the radius,
/// so an author draws a bigger box for a bigger loop and sees in the editor
/// where it will be. Optional `segments` (polygon resolution, default 24, min
/// 3). The converter generates the closed polygon at conversion and emits it
/// into the `chains` channel that `SurfaceChain` uses.
///
/// ⛔ There is no `radius` field. It was the loop's size while the box was a
/// 16 px marker, so the editor showed a dot where a 400 px loop would be; two
/// sizes for one loop is one too many.
pub(super) fn convert_surface_loop(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    if (size.x - size.y).abs() > 1.0 {
        return Err(format!(
            "SurfaceLoop's box is its circle and must be square, not {}x{}",
            size.x, size.y
        ));
    }
    let radius = size.x.min(size.y) * 0.5;
    if radius <= 0.0 {
        return Err("SurfaceLoop's box is its circle and must have a size".to_string());
    }
    let center = min + size * 0.5;
    // ATTACHED: a runnable loop joined to a floor chain (ramp → revolution →
    // crossover deck → runout), built where the box is. The ramp climbs from
    // the floor to the circle's bottom. The spans default to the proportions
    // of the Sanic speedway's loop (radius 180: approach 460, deck 280,
    // runout 720).
    let attach_to = field_string(entity, "attach_to").unwrap_or_default();
    if !attach_to.is_empty() {
        let span = |field: &str, default: f32| -> Result<f32, String> {
            let value = field_f32(entity, field).unwrap_or(default);
            if value < 0.0 {
                return Err(format!("SurfaceLoop `{field}` must not be negative"));
            }
            Ok(value)
        };
        let center_x = center.x + ctx.offset.x;
        let approach = span("approach", radius * 460.0 / 180.0)?;
        let deck = span("deck", radius * 280.0 / 180.0)?;
        let runout = span("runout", radius * 720.0 / 180.0)?;
        return Ok(RoomEmission {
            loop_attachments: vec![super::LoopAttachment {
                name: name.to_string(),
                floor: attach_to,
                center: ae::Vec2::new(center_x, center.y + ctx.offset.y),
                ramp_start_x: center_x - approach,
                radius,
                overpass_end_x: center_x + deck,
                runout_end_x: center_x + runout,
            }],
            ..Default::default()
        });
    }
    let segments = field_i32(entity, "segments").unwrap_or(24).max(3) as usize;
    // Decreasing-angle winding → inward normals (interior-rideable). Vertex k at
    // angle -2πk/n: the first segment heads "up" the right wall, and the shared
    // `(t.y,-t.x)` rule points its normal toward the center.
    let points: Vec<ae::Vec2> = (0..segments)
        .map(|k| {
            let theta = -std::f32::consts::TAU * (k as f32) / (segments as f32);
            center + ae::Vec2::new(theta.cos(), theta.sin()) * radius
        })
        .collect();
    let points = offset_points(points, ctx.offset);
    let loop_chain = ae::SurfaceChain::closed_loop(name, points);
    let problems = loop_chain.validate();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(RoomEmission::chain(loop_chain))
}

/// The four corners a [`convert_surface_ramp`] fillet can round.
///
/// Named by the two surfaces it joins, in travel order: `FloorToRightWall` runs
/// along a floor in `+x` and turns up a wall on its right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RampOrientation {
    FloorToRightWall,
    FloorToLeftWall,
    CeilingToRightWall,
    CeilingToLeftWall,
}

impl RampOrientation {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "FloorToRightWall" => Some(Self::FloorToRightWall),
            "FloorToLeftWall" => Some(Self::FloorToLeftWall),
            "CeilingToRightWall" => Some(Self::CeilingToRightWall),
            "CeilingToLeftWall" => Some(Self::CeilingToLeftWall),
            _ => None,
        }
    }

    /// The SOLID corner the fillet rounds, within the marker's box.
    fn corner(self, min: ae::Vec2, max: ae::Vec2) -> ae::Vec2 {
        // `+y` is DOWN, so a floor is at `max.y` and a ceiling at `min.y`.
        match self {
            Self::FloorToRightWall => ae::Vec2::new(max.x, max.y),
            Self::FloorToLeftWall => ae::Vec2::new(min.x, max.y),
            Self::CeilingToRightWall => ae::Vec2::new(max.x, min.y),
            Self::CeilingToLeftWall => ae::Vec2::new(min.x, min.y),
        }
    }

    /// Unit vector from the corner toward the arc center (into the open room).
    /// Each component is `±1`, so the base arc table mirrors by sign.
    fn into_room(self) -> ae::Vec2 {
        match self {
            Self::FloorToRightWall => ae::Vec2::new(-1.0, -1.0),
            Self::FloorToLeftWall => ae::Vec2::new(1.0, -1.0),
            Self::CeilingToRightWall => ae::Vec2::new(-1.0, 1.0),
            Self::CeilingToLeftWall => ae::Vec2::new(1.0, 1.0),
        }
    }
}

/// `SurfaceRamp`: the quarter-circle fillet that lets a momentum body carry its
/// speed from a floor onto a wall (math in `docs/architecture/spatial-model.md`
/// §`SurfaceRamp`).
///
/// Fields: `radius` (px, required), `orientation` (one of the four
/// [`RampOrientation`] names, default `FloorToRightWall`), `segments` (polygon
/// resolution, default 8, min 2).
///
/// AMBITION_REVIEW(spatial): the arc table is the doc's table for the base
/// orientation. Do not hand-derive the winding per orientation: mirroring the
/// point list flips the sign of `normal = (t.y, -t.x)`. The converter derives
/// the order instead. A fillet's normal points from the arc toward its center,
/// so the list is reversed when the first segment's normal points away. The
/// winding oracle (`surface_ramp_winding_oracle`) rides each orientation.
pub(super) fn convert_surface_ramp(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let radius = field_f32(entity, "radius").unwrap_or(0.0);
    if radius <= 0.0 {
        return Err("SurfaceRamp requires a positive `radius`".to_string());
    }
    let orientation = match field_string(entity, "orientation") {
        Some(s) => RampOrientation::parse(&s)
            .ok_or_else(|| format!("SurfaceRamp: unknown orientation `{s}`"))?,
        None => RampOrientation::FloorToRightWall,
    };
    let segments = field_i32(entity, "segments").unwrap_or(8).max(2) as usize;

    let points = surface_ramp_points(
        orientation.corner(min, min + size),
        radius,
        orientation,
        segments,
    );
    let points = offset_points(points, ctx.offset);
    let chain = ae::SurfaceChain::open(name, points);
    let problems = chain.validate();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(RoomEmission::chain(chain))
}

/// The arc, in the order that makes its normals point into the room.
///
/// Base table (spatial-model.md, `+y` is DOWN, `FloorToRightWall`, corner
/// `(x1, y0)`):
///
/// ```text
/// C    = (x1 − r, y0 − r)
/// P(θ) = C + r · (sin θ, cos θ),  θ ∈ [0°, 90°]
/// P(0°)  = (x1 − r, y0)   — tangent on the floor
/// P(90°) = (x1, y0 − r)   — tangent on the wall
/// ```
///
/// The other three orientations are axis mirrors of this table, applied by the
/// `±1` components of `into_room()`.
pub fn surface_ramp_points(
    corner: ae::Vec2,
    radius: f32,
    orientation: RampOrientation,
    segments: usize,
) -> Vec<ae::Vec2> {
    let sign = orientation.into_room();
    let center = corner + sign * radius;
    let n = segments.max(2);
    let mut points: Vec<ae::Vec2> = (0..=n)
        .map(|k| {
            let theta = std::f32::consts::FRAC_PI_2 * (k as f32) / (n as f32);
            // Base table, mirrored by `sign`. `sin` runs along the wall axis and `cos`
            // along the floor axis, as in the doc.
            center + ae::Vec2::new(-sign.x * theta.sin(), -sign.y * theta.cos()) * radius
        })
        .collect();

    // Derive the winding. `SurfaceChain`'s outward normal is `(t.y, -t.x)`; on a
    // fillet it must point from the surface toward the arc center. If the first
    // segment's normal does not, reverse the list.
    let t = (points[1] - points[0]).normalize_or_zero();
    let normal = ae::Vec2::new(t.y, -t.x);
    if normal.dot(center - points[0]) < 0.0 {
        points.reverse();
    }
    points
}

pub(super) fn convert_kinematic_path(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let offset = ctx.offset;
    let route = field_string(entity, "points").unwrap_or_default();
    let (points, stops) = parse_points(&route, true)
        .map_err(|fault| format!("KinematicPath `{name}` field `points`: {fault}"))?;
    let points = offset_points(points, offset);
    if points.len() < 2 {
        return Err("KinematicPath requires at least two points".to_string());
    }
    let speed = field_f32(entity, "speed").unwrap_or(100.0);
    if speed <= 0.0 {
        return Err("KinematicPath speed must be positive".to_string());
    }
    // `Timetable` is a loop that keeps the day clock's time (story mechanics
    // SM1 T4). `Shuttle` keeps it too, and goes out and back.
    let mode_name = field_string(entity, "mode").unwrap_or_else(|| "PingPong".to_string());
    let timetabled = match mode_name.trim().to_ascii_lowercase().as_str() {
        "timetable" => Some(ambition_platformer2d_core::KinematicPathMode::Loop),
        "shuttle" => Some(ambition_platformer2d_core::KinematicPathMode::PingPong),
        _ => None,
    };
    let path = ambition_platformer2d_core::KinematicPath {
        points,
        speed,
        mode: timetabled.unwrap_or_else(|| parse_path_mode(&mode_name)),
        start_offset_seconds: field_f32(entity, "start_offset_seconds")
            .or_else(|| field_f32(entity, "start_offset"))
            .unwrap_or(0.0)
            .max(0.0),
        stops,
    };
    ambition_platformer2d_core::PreparedPath::prepare(&path)
        .map_err(|fault| format!("KinematicPath `{name}` fields `points`/`speed`/`start_offset_seconds`: {fault}"))?;
    Ok(RoomEmission::kinematic_path(
        KinematicPathSpec::new(kinematic_path_lookup_id(entity, &name), name, object_aabb(min, size), path)
            .with_timetable(timetabled.is_some()),
    ))
}

/// A `SceneryCard`: one card of the room's spatial scenery. Presentation
/// only, so its box may lie outside the room (see
/// [`ambition_platformer2d_world::rooms::SceneryCardSpec`]).
pub(super) fn convert_scenery_card(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    use ambition_platformer2d_world::rooms::{SceneryCardSpec, SceneryPlane};
    let (entity, _name, min, size) = ctx.parts();
    let kind = field_text(entity, "kind").ok_or_else(|| "SceneryCard requires a non-empty kind.".to_string())?;
    let plane_text = field_string(entity, "plane").unwrap_or_default();
    let plane = SceneryPlane::parse(&plane_text)
        .ok_or_else(|| format!("SceneryCard `plane` must be xy, xz or zy, not '{plane_text}'."))?;
    let colour = |name: &str| -> Result<Option<[f32; 3]>, String> {
        let Some(text) = field_text(entity, name) else { return Ok(None) };
        super::parse_block_color(&text)
            .map(|[r, g, b, _]| Some([r, g, b]))
            .ok_or_else(|| format!("SceneryCard `{name}` must be #rrggbb, not '{text}'."))
    };
    let numbers = |name: &str, count: usize| -> Result<Option<Vec<f32>>, String> {
        let Some(text) = field_text(entity, name) else { return Ok(None) };
        let values: Result<Vec<f32>, _> = text.split(',').map(|part| part.trim().parse::<f32>()).collect();
        match values {
            Ok(values) if values.len() == count && values.iter().all(|value| value.is_finite()) => Ok(Some(values)),
            _ => Err(format!("SceneryCard `{name}` must be {count} numbers separated by commas, not '{text}'.")),
        }
    };
    let haze = colour("haze_color")?.map_or([0.0; 4], |[r, g, b]| {
        [r, g, b, field_f32(entity, "haze").unwrap_or(0.0).clamp(0.0, 1.0)]
    });
    let clip = numbers("clip", 4)?.map(|v| [v[0], v[1], v[2], v[3]]);
    if clip.is_some_and(|[x0, y0, x1, y1]| !(0.0 <= x0 && x0 < x1 && x1 <= 1.0 && 0.0 <= y0 && y0 < y1 && y1 <= 1.0)) {
        return Err("SceneryCard `clip` must be a nonempty normalized rectangle.".into());
    }
    let count = |name: &str| field_i32(entity, name).unwrap_or(1).clamp(1, 64) as u32;
    // The exact box, when the composition's is not whole units; the LDtk box
    // is its rounding, for the editor.
    let (min, size) = match numbers("box", 4)? {
        Some(v) if v[2] > 0.0 && v[3] > 0.0 => (ctx.offset + ae::Vec2::new(v[0], v[1]), ae::Vec2::new(v[2], v[3])),
        Some(_) => return Err("SceneryCard `box` must have a positive size.".into()),
        None => (min, size),
    };
    Ok(RoomEmission {
        scenery: vec![SceneryCardSpec {
            id: field_text(entity, "id").unwrap_or_else(|| entity.iid.clone()),
            kind,
            plane,
            min,
            size,
            depth: field_f32(entity, "depth").unwrap_or(0.0),
            flip_x: field_bool(entity, "flip_x").unwrap_or(false),
            paint: field_i32(entity, "paint").unwrap_or(0),
            tint: colour("tint")?.unwrap_or([1.0; 3]),
            opacity: field_f32(entity, "opacity").unwrap_or(1.0).clamp(0.0, 1.0),
            haze,
            repeat: [count("repeat_x"), count("repeat_y")],
            clip,
            skirt: field_f32(entity, "skirt").unwrap_or(0.0).max(0.0),
            foot: field_f32(entity, "foot").unwrap_or(1.0).clamp(0.0, 1.0),
            frame: field_i32(entity, "frame").unwrap_or(0).max(0) as u32,
            animated: field_bool(entity, "animated").unwrap_or(false),
        }],
        ..RoomEmission::default()
    })
}

pub(super) fn convert_prop(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    use ambition_entity_catalog::placements::{BreakableSpec, FractureProgress};
    use ambition_platformer2d_world::rooms::PropDraw;
    use crate::surfaces::{
        parse_breakable_reward, parse_fracture_profile, parse_fracture_progress,
        parse_fracture_style, parse_solid_return, parse_timed_respawn,
    };
    let kind = field_text(entity, "kind")
        .ok_or_else(|| "Prop requires a non-empty kind.".to_string())?;
    let draw = match field_string(entity, "draw").as_deref().map(str::trim) {
        None | Some("" | "Decoration") => PropDraw::Decoration,
        Some("Structure") => PropDraw::Structure,
        Some("Enclosure") => PropDraw::Enclosure,
        Some(draw) => return Err(format!("Unknown prop draw policy '{draw}'.")),
    };
    let prop = PropSpec {
        id: field_text(entity, "id").unwrap_or_else(|| entity.iid.clone()),
        name,
        kind,
        pos: min + size * 0.5,
        rotation_radians: 0.0,
        size,
        flip_x: field_bool(entity, "flip_x").unwrap_or(false),
        flip_y: field_bool(entity, "flip_y").unwrap_or(false),
        draw,
        draw_order: None,
        scenery_depth: field_f32(entity, "scenery_depth"),
        present_when: placement_presence(entity)?,
    };
    let grounding = super::PropGrounding::parse(field_text(entity, "support_surface"), field_text(entity, "support_base"))?;
    if !field_bool(entity, "breakable").unwrap_or(false) {
        return Ok(RoomEmission { prop_grounding: grounding, ..RoomEmission::prop(prop) });
    }
    if grounding.is_some() {
        return Err("surface support requires a decorative prop".into());
    }
    let hp = field_i32(entity, "max_hp").unwrap_or(1);
    if hp < 1 {
        return Err("A breakable prop requires positive max_hp.".into());
    }
    let mut spec = BreakableSpec::new(hp);
    spec.material = parse_fracture_profile(entity)?;
    spec.fracture_style = parse_fracture_style(entity)?;
    spec.fracture_progress = parse_fracture_progress(entity)?
        .unwrap_or(if hp > 1 { FractureProgress::Cracks } else { FractureProgress::None });
    spec.respawn = parse_timed_respawn(entity)?.into();
    spec.reward = parse_breakable_reward(entity)?;
    spec.break_banner = field_bool(entity, "break_banner").unwrap_or(false);
    spec.blast_only = field_bool(entity, "blast_only").unwrap_or(false);
    spec.unbreakable = field_bool(entity, "unbreakable").unwrap_or(false);
    spec.counter_damage = field_i32(entity, "counter_damage").unwrap_or(0);
    spec.solid_return = parse_solid_return(entity)?;
    let appearance = prop.appearance(0);
    if !appearance.is_valid() {
        return Err("A breakable prop requires a positive appearance size.".into());
    }
    spec.appearance = Some(appearance);
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        prop.id,
        PlacementSchema::Breakable(spec),
        object_aabb(min, size),
    );
    record.name = prop.name;
    record.present_when = prop.present_when;
    Ok(RoomEmission::placement(record))
}

pub(super) fn convert_npc_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // An NpcSpawn carries a `character_id` that keys into
    // `assets/data/character_catalog.ron`. This crate has no catalog dependency,
    // so `Authored.name` holds the character_id (the entity name is always
    // "NpcSpawn"). `spawn_static::lower_interactable_placement` resolves the
    // display name from the catalog at spawn, using the character_id in
    // `InteractionKindSpec::Npc`.
    //
    // The three ids below are read with `field_text`, the rule the content
    // validator judges them by: an id is its trimmed value, and a blank id is
    // no id.
    let character_id = field_text(entity, "character_id");
    let display_name = character_id.clone().unwrap_or(name);
    let interactable = ambition_platformer2d_world::rooms::InteractableSpec::new(
        field_string(entity, "prompt").unwrap_or_else(|| "Talk".to_string()),
        ambition_platformer2d_world::rooms::InteractionKindSpec::Npc {
            character_id,
            dialogue_id: field_text(entity, "dialogue_id"),
            // Optional `patrol_radius`: a lane-radius parameter for a patrol brain
            // preset. It does not select the brain.
            patrol_radius: field_f32(entity, "patrol_radius").unwrap_or(0.0),
            patrol_path_id: field_string(entity, "path_id"),
            // Optional initial brain preset override. Absent or empty uses the
            // character's catalog `default_brain`.
            brain_override: field_text(entity, "brain_override"),
        },
    )
    .requiring_facing(field_bool(entity, "requires_facing").unwrap_or(false));
    let (iid, name, aabb) = authored_triple(entity, display_name, min, size);
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        field_text(entity, "id").unwrap_or(iid),
        PlacementSchema::Interactable(interactable),
        aabb,
    );
    record.name = name;
    record.present_when = placement_presence(entity)?;
    // A prize behind a stage door arrives behind the playable plane.
    record.arrives_in = spawn_plane(entity, "arrives_in", "NpcSpawn", &record.name)?;
    let voice_of = field_text(entity, "voice_of");
    if voice_of.is_some() && field_text(entity, "rides").is_some() {
        return Err(format!("NpcSpawn `{}` authors `rides` and `voice_of`: it stands on a platform, or it is the voice of one", record.name));
    }
    record.starts = ambition_platformer2d_world::placements::BodyStart {
        voice: voice_of.is_some(),
        // The place on the platform is measured when the area has all its
        // platforms (`settle_riders`): until then `along` is the placement's x.
        rides: field_text(entity, "rides").or(voice_of).map(|platform| ambition_platformer2d_world::placements::Ride {
            platform,
            along: min.x + size.x * 0.5,
        }),
        pose: field_text(entity, "pose"),
        facing: match field_text(entity, "facing").as_deref() {
            None => None,
            Some("Left") => Some(ambition_platformer2d_world::rooms::SpawnFacing::Left),
            Some("Right") => Some(ambition_platformer2d_world::rooms::SpawnFacing::Right),
            Some(other) => {
                return Err(format!("NpcSpawn `{}` authors facing `{other}`, which is not one of Left / Right", record.name))
            }
        },
    };
    Ok(RoomEmission::placement(record))
}

pub(super) fn convert_pickup_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let mut pickup = ambition_platformer2d_world::rooms::PickupSpec::new(parse_pickup_kind(
        &field_string(entity, "kind").unwrap_or_else(|| "health:1".to_string()),
    ));
    // Optional animated sprite sheet (a `GameAssets` prop kind), for example a
    // spinning ring. The reward stays on `kind`.
    if let Some(sprite) = field_string(entity, "sprite").filter(|s| !s.trim().is_empty()) {
        pickup.sprite = Some(sprite.trim().to_string());
    }
    // Q152: a pickup can regrow on the world clock, in the grammar a breakable
    // respawns in. A misspelled policy is refused, not read as `Never`.
    // Q154: a pickup that authors no policy is back when its room is built
    // again; `Never` must be written to mean gone for the run.
    let authored_policy = field_string(entity, "respawn").is_some_and(|raw| !raw.trim().is_empty());
    pickup.respawn = match crate::surfaces::parse_timed_respawn(entity)
        .map_err(|error| format!("PickupSpawn `{name}`: {error}"))?
    {
        crate::surfaces::SurfaceRespawn::Never if !authored_policy => {
            ambition_entity_catalog::placements::HazardRespawn::OnRoomReload
        }
        // A pickup's `Never` is already remembered in the save (Q154), so
        // `Persistent` is that.
        crate::surfaces::SurfaceRespawn::Never | crate::surfaces::SurfaceRespawn::Persistent => {
            ambition_entity_catalog::placements::HazardRespawn::Never
        }
        crate::surfaces::SurfaceRespawn::OnRoomReload => {
            ambition_entity_catalog::placements::HazardRespawn::OnRoomReload
        }
        crate::surfaces::SurfaceRespawn::AfterSeconds(seconds) => {
            ambition_entity_catalog::placements::HazardRespawn::AfterSeconds(seconds)
        }
    };
    let (id, name, aabb) = authored_triple(entity, name, min, size);
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        id,
        PlacementSchema::Pickup(pickup),
        aabb,
    );
    record.name = name;
    Ok(RoomEmission::placement(record))
}

pub(super) fn convert_ground_item(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // Authored held-item pickup. `held_item` is a held-item registry id (`meteor`,
    // `bomb`, `puppy_slug_gun`, `gun_sword`, ...). It resolves to a `HeldItemSpec`
    // at spawn. An unregistered or feature-gated id makes the item not appear; the
    // room load does not fail.
    let held_item = field_string(entity, "held_item").unwrap_or_default();
    if held_item.trim().is_empty() {
        return Err("GroundItem requires non-empty `held_item` field".to_string());
    }
    let id = field_string(entity, "id")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| entity.iid.clone());
    Ok(RoomEmission::ground_item(
        ambition_platformer2d_world::rooms::GroundItemSpec {
            id,
            name,
            held_item: held_item.trim().to_string(),
            pos: min + size * 0.5,
            half_extent: size * 0.5,
            regrow_seconds: field_f32(entity, "regrow_seconds").filter(|seconds| *seconds > 0.0),
            regrow_limit: field_i32(entity, "regrow_limit").filter(|limit| *limit > 0).map(|limit| limit as u32),
            hang_seconds: field_f32(entity, "hang_seconds").filter(|seconds| *seconds > 0.0),
            errand_only_where_placed: field_bool(entity, "errand_only_where_placed").unwrap_or(false),
        },
    ))
}

/// A `PortalGunSpawn` is the portal gun lying in the room: an ordinary ground
/// item (`portal_gun`), as a `GroundItem` naming it would be. `id` and `name`
/// are optional. Not behind `portal_ldtk`: the gun is an item, and a build
/// without portals lays it down like any other.
pub(super) fn convert_portal_gun_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let id = field_string(entity, "id")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| entity.iid.clone());
    Ok(RoomEmission::ground_item(
        ambition_platformer2d_world::rooms::GroundItemSpec {
            regrow_seconds: None,
            regrow_limit: None,
            hang_seconds: None,
            errand_only_where_placed: false,
            id,
            name,
            held_item: "portal_gun".to_string(),
            pos: min + size * 0.5,
            half_extent: size * 0.5,
        },
    ))
}

#[cfg(feature = "portal_ldtk")]
pub(super) fn convert_portal(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // `color` names the pair (its partner is the linked exit). `normal` is the
    // surface the portal sits on (up = floor, down = ceiling, left = right wall,
    // right = left wall; y is down), or for a portal on a slope the angle of its
    // normal in degrees from up toward the right (`"30"`: a floor that falls to
    // the right). The box is drawn on the surface, and
    // `settle_portals_on_faces` puts its center on the face of that wall, or
    // on the line a slanted one is drawn on.
    let color_str = field_string(entity, "color").unwrap_or_default();
    let color = ambition_platformer2d_world::rooms::PortalChannelColorSpec::from_name(&color_str)
        .ok_or_else(|| format!("Portal '{name}' has unknown color '{color_str}'"))?;
    let normal = match field_string(entity, "normal").as_deref().map(str::trim) {
        Some("down") => ae::Vec2::new(0.0, 1.0),
        Some("left") => ae::Vec2::new(-1.0, 0.0),
        Some("right") => ae::Vec2::new(1.0, 0.0),
        Some("up") | None => ae::Vec2::new(0.0, -1.0),
        Some(other) => match other.parse::<f32>() {
            Ok(degrees) if degrees.is_finite() => {
                let a = degrees.to_radians();
                ae::Vec2::new(a.sin(), -a.cos())
            }
            _ => return Err(format!("Portal '{name}' has unknown normal '{other}' (up/down/left/right or degrees)")),
        },
    };
    // Explicit link id (preferred pairing). Empty or absent uses color pairing.
    let link = field_string(entity, "link")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    // Authored opening size: the box dimension along the surface. Floor or
    // ceiling (vertical normal) → width; wall → height.
    let along = if normal.x.abs() > 0.5 { size.y } else { size.x };
    let half_length = (along > 1.0).then_some(along * 0.5);
    // How its connection chooses its map convention; absent or empty rotates.
    let convention = match field_string(entity, "convention").as_deref().map(str::trim) {
        None | Some("") => ambition_entity_catalog::placements::PortalConventionSpec::default(),
        Some(word) => ambition_entity_catalog::placements::PortalConventionSpec::from_name(word).ok_or_else(|| {
            format!("Portal '{name}' has unknown convention '{word}' (rotation/reflection/automatic)")
        })?,
    };
    // The face center (`min + size*0.5`) is the placement record's
    // `aabb.center()`, so the Tier-0 mirror stores only `normal`, color, link, and
    // half_length. The actor lowering derives `pos` from the record aabb.
    let aabb = object_aabb(min, size);
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        authored_id(entity),
        PlacementSchema::Portal(ambition_entity_catalog::placements::PortalSchema {
            color,
            normal: [normal.x, normal.y],
            link,
            half_length,
            convention,
        }),
        aabb,
    );
    record.name = name;
    Ok(RoomEmission::placement(record))
}

/// How far past the authored box of a portal its wall's face can be, in px.
#[cfg(feature = "portal_ldtk")]
const PORTAL_FACE_SLACK: f32 = 2.0;

/// Put each authored portal on the face of the wall it is drawn on.
///
/// The aperture of a portal is ON its wall, not in it (Jon, 2026-10-10): a
/// body goes into the face of a wall and comes out of the face of the other.
/// An author draws a box on the wall, some px thick, and the center of the
/// box was the plane. But a box is drawn in the wall, or against it, or
/// across its face, so its center was some px behind the face or in front of
/// it (`portal_lab`, measured: from 10 px in the wall to 8 px in front of
/// it). The line of the portal was drawn off the wall, and a body crossed
/// off the wall.
///
/// So the box says which face, and the face says where: the box moves along
/// its normal until its center is on the nearest face of that normal that
/// goes through the box (with [`PORTAL_FACE_SLACK`]). A box with no such
/// face keeps its center: a portal in open air.
#[cfg(feature = "portal_ldtk")]
pub(super) fn settle_portals_on_faces(
    placements: &mut [ambition_platformer2d_world::placements::PlacementRecord],
    blocks: &[ae::Block],
    chains: &[ae::SurfaceChain],
) {
    for record in placements {
        let PlacementSchema::Portal(schema) = &record.schema else {
            continue;
        };
        let normal = ae::Vec2::new(schema.normal[0], schema.normal[1]);
        // A slanted portal is on a line: its center goes along its normal onto
        // the nearest segment that faces the same way.
        if normal.x.abs() > 1.0e-3 && normal.y.abs() > 1.0e-3 {
            let center = (record.aabb.min + record.aabb.max) * 0.5;
            let reach = (record.aabb.max - record.aabb.min).length() * 0.5 + PORTAL_FACE_SLACK;
            let mut nearest: Option<f32> = None;
            for chain in chains {
                for i in 0..chain.segment_count() {
                    let (a, b) = chain.segment(i);
                    let t = b - a;
                    let n = ae::Vec2::new(t.y, -t.x).normalize_or_zero();
                    if n.dot(normal) < 0.99 {
                        continue;
                    }
                    let offset = (a - center).dot(n) / normal.dot(n);
                    let on = center + normal * offset;
                    let along = (on - a).dot(t) / t.length_squared();
                    if (0.0..=1.0).contains(&along) && offset.abs() <= reach && nearest.is_none_or(|best| offset.abs() < best.abs()) {
                        nearest = Some(offset);
                    }
                }
            }
            if let Some(offset) = nearest {
                record.aabb.min += normal * offset;
                record.aabb.max += normal * offset;
            }
            continue;
        }
        let tangent = ae::Vec2::new(normal.y.abs(), normal.x.abs());
        let center = (record.aabb.min + record.aabb.max) * 0.5;
        let half = (record.aabb.max - record.aabb.min) * 0.5;
        let reach = half.dot(ae::Vec2::new(normal.x.abs(), normal.y.abs())) + PORTAL_FACE_SLACK;
        // How far along the normal the nearest face is: negative is behind
        // the center of the box.
        let mut nearest: Option<f32> = None;
        for block in blocks {
            if !matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay) {
                continue;
            }
            // The face of the block that looks along `normal`.
            let face = ae::Vec2::new(
                if normal.x > 0.0 { block.aabb.max.x } else { block.aabb.min.x },
                if normal.y > 0.0 { block.aabb.max.y } else { block.aabb.min.y },
            );
            let along = center.dot(tangent);
            let (from, to) = (block.aabb.min.dot(tangent), block.aabb.max.dot(tangent));
            if along < from || along > to {
                continue;
            }
            let offset = (face - center).dot(normal);
            if offset.abs() <= reach && nearest.is_none_or(|best| offset.abs() < best.abs()) {
                nearest = Some(offset);
            }
        }
        if let Some(offset) = nearest {
            record.aabb.min += normal * offset;
            record.aabb.max += normal * offset;
        }
    }
}

// Portal entities need the `portal_ldtk` feature. Without it, register
// converters that fail with an error, so LDtk does not drop portal entities
// without notice.
#[cfg(not(feature = "portal_ldtk"))]
pub(super) fn convert_portal(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    portal_compiled_out(ctx)
}

#[cfg(not(feature = "portal_ldtk"))]
fn portal_compiled_out(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    Err(format!(
        "portal-authored entity '{}' encountered, but the portal \
         LDtk converter is compiled out (enable the `portal_ldtk` cargo \
         feature to author portal entities)",
        ctx.entity.identifier
    ))
}

/// The depth plane a `field` of `entity` names: absent, blank or
/// `Playable` is the playable plane.
fn spawn_plane(
    entity: &LdtkEntityInstance,
    field: &str,
    kind: &str,
    name: &str,
) -> Result<ambition_platformer2d_world::rooms::SpawnPlane, String> {
    match field_string(entity, field).as_deref().map(str::trim) {
        None | Some("") | Some("Playable") => Ok(ambition_platformer2d_world::rooms::SpawnPlane::Playable),
        Some("Behind") => Ok(ambition_platformer2d_world::rooms::SpawnPlane::Behind),
        Some(other) => Err(format!("{kind} `{name}` authors {field} `{other}`, which is not one of Playable / Behind")),
    }
}

/// Measure each rider's place on its platform from where the two are drawn.
/// A platform that the area does not have is refused.
pub(super) fn settle_riders(
    placements: &mut [ambition_platformer2d_world::placements::PlacementRecord],
    platforms: &[ambition_platformer2d_world::platforms::MovingPlatformSpec],
) -> Vec<String> {
    let mut problems = Vec::new();
    for record in placements {
        let voice = record.starts.voice;
        let Some(ride) = record.starts.rides.as_mut() else { continue };
        match platforms.iter().find(|platform| platform.id == ride.platform) {
            // It would never answer.
            Some(platform) if voice && platform.stands_up.is_none() => problems.push(format!(
                "`{}` is the voice of `{}`, which has no other form (`stands_up`)",
                record.name, ride.platform
            )),
            Some(platform) => ride.along -= platform.start_pos.x,
            None => problems.push(format!(
                "`{}` rides or speaks for `{}`, which is not a MovingPlatform id in this active area",
                record.name, ride.platform
            )),
        }
    }
    problems
}

/// Each switch that is worked through a prop names one of its own area.
pub(super) fn switches_without_their_prop(
    placements: &[ambition_platformer2d_world::placements::PlacementRecord],
    props: &[PropSpec],
) -> Vec<String> {
    placements
        .iter()
        .filter_map(|record| {
            let PlacementSchema::Interactable(interactable) = &record.schema else { return None };
            let named = interactable.prop.as_ref()?;
            // A prop that takes hits has a placement and draws from its live state.
            let permanent = placements.iter().any(|other| &other.name == named
                && matches!(&other.schema, PlacementSchema::Breakable(spec) if spec.appearance.is_some() && spec.unbreakable));
            (!permanent && !props.iter().any(|prop| &prop.name == named))
                .then(|| format!("`{}` is worked through `{named}`, which is not a Prop name in this active area", record.id.as_str()))
        })
        .collect()
}

/// The `reward` field of a placement that awards something, in the words of a
/// chest's. Blank is none; a misspelling, which a chest would keep as a kind
/// that grants nothing, is refused.
fn authored_reward(
    entity: &LdtkEntityInstance,
    identifier: &str,
    name: &str,
) -> Result<Option<ambition_platformer2d_world::rooms::PickupKind>, String> {
    use ambition_platformer2d_world::rooms::PickupKind;
    let Some(reward) = field_string(entity, "reward").map(|raw| raw.trim().to_owned()).filter(|raw| !raw.is_empty()) else {
        return Ok(None);
    };
    match parse_pickup_kind(&reward) {
        PickupKind::Item { item_id } if !item_id.trim().is_empty() => Ok(Some(PickupKind::Item { item_id })),
        PickupKind::StoryFlag { flag } if !flag.trim().is_empty() => Ok(Some(PickupKind::StoryFlag { flag })),
        kind @ (PickupKind::Health { amount } | PickupKind::Currency { amount }) if amount > 0 => Ok(Some(kind)),
        _ => Err(format!(
            "{identifier} `{name}` authors reward `{reward}`, which is not one of \
             item:<id> / currency:<amount> / health:<amount> / flag:<flag>"
        )),
    }
}

fn authored_id(entity: &LdtkEntityInstance) -> String {
    field_string(entity, "id")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| entity.iid.clone())
}

pub(super) fn convert_shrine(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    Ok(RoomEmission::shrine(
        ambition_platformer2d_world::rooms::ShrineSpec {
            after_rest: field_text(entity, "after_rest"),
            prompt: field_text(entity, "prompt").unwrap_or_else(|| "Rest".into()),
            alternate: match (field_text(entity, "alternate_prompt"), field_text(entity, "prompt_when")) {
                (Some(text), Some(when)) => Some(ambition_platformer2d_world::rest_points::AlternatePrompt {
                    text, when: ambition_platformer2d_world::placements::PresenceCondition::parse(&when)?,
                }),
                (None, None) => None,
                _ => return Err(format!("Station {name} needs both alternate_prompt and prompt_when.")),
            },
            id: authored_id(entity),
            name,
            pos: min + size * 0.5,
            half_extent: size * 0.5,
        },
    ))
}

pub(super) fn convert_gravity_zone(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // `dir` names the gravity direction inside the zone; default up (the demo).
    let dir = match field_string(entity, "dir").as_deref().map(str::trim) {
        Some("down") => ae::Vec2::new(0.0, 1.0),
        Some("left") => ae::Vec2::new(-1.0, 0.0),
        Some("right") => ae::Vec2::new(1.0, 0.0),
        _ => ae::Vec2::new(0.0, -1.0),
    };
    Ok(RoomEmission::gravity_zone(
        ambition_platformer2d_world::rooms::GravityZoneSpec {
            id: authored_id(entity),
            name,
            center: min + size * 0.5,
            half_extent: size * 0.5,
            dir,
            oscillate_amplitude: field_f32(entity, "oscillate_amplitude").unwrap_or(0.0),
            oscillate_freq: field_f32(entity, "oscillate_freq").unwrap_or(1.0),
        },
    ))
}

pub(super) fn convert_cabin(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    use ambition_platformer2d_world::cabins::{Cabin, Doors};
    let (entity, _, min, size) = ctx.parts();
    let text = |field| field_string(entity, field)
        .map(|value| value.trim().to_owned()).filter(|s| !s.is_empty());
    let doors = match text("doors").as_deref() {
        Some("Left") => Doors::Left,
        Some("Right") => Doors::Right,
        Some("Both") | None => Doors::Both,
        Some(other) => return Err(format!("Cabin doors must be Left, Right or Both, got '{other}'")),
    };
    Ok(RoomEmission {
        cabins: vec![Cabin {
            id: authored_id(entity),
            bounds: ae::aabb_from_min_size(min, size),
            rides: text("rides"),
            doors,
            floor: text("floor"),
            roof: text("roof"),
        }],
        ..Default::default()
    })
}

pub(super) fn convert_chest_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let mut chest = ambition_platformer2d_world::rooms::ChestSpec::new(
        field_string(entity, "reward").map(|value| parse_pickup_kind(&value)),
    );
    chest.opened = field_bool(entity, "opened").unwrap_or(false);
    chest.renews = field_bool(entity, "renews").unwrap_or(false);
    chest.look = field_string(entity, "look")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    let (id, name, aabb) = authored_triple(entity, name, min, size);
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        id,
        PlacementSchema::Chest(chest),
        aabb,
    );
    record.name = name;
    Ok(RoomEmission::placement(record))
}

pub(super) fn convert_enemy_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let authored_brain = field_string(entity, "brain").unwrap_or_default();
    let authored_brain = authored_brain.trim();
    // The patrol path is a native reference. `path_ref` is an LDtk `EntityRef` to
    // a `KinematicPath`. The editor draws the link, tools find it from the schema,
    // and LDtk's referential integrity catches a missing target.
    //
    // The old `Patrol:<id>` string is refused. If it fell through to
    // `CharacterBrain::Custom`, an unmigrated placement would look valid. Delete
    // this arm when no `.ldtk` in the repo uses the prefix:
    //   grep -l '"Patrol:' game/*/assets/worlds/*.ldtk
    if authored_brain.starts_with("Patrol:") {
        return Err(format!(
            "EnemySpawn `{name}` authors brain `{authored_brain}`. The `Patrol:` \
             prefix is retired: author the patrol path as a `path_ref` EntityRef \
             pointing at the KinematicPath, and clear `brain`."
        ));
    }
    let path_ref = ctx
        .kinematic_path_ref("path_ref")
        .map_err(|problem| format!("EnemySpawn `{name}` {problem}"))?;
    // One authority per placement. A `path_ref` together with `Guard:96` gives two
    // answers to "what drives this body"; refuse instead of picking one.
    if path_ref.is_some() && !authored_brain.is_empty() {
        return Err(format!(
            "EnemySpawn `{name}` authors both `path_ref` and brain \
             `{authored_brain}`. A placement states what drives it once: a \
             `path_ref` IS the patrol brain, so clear `brain`."
        ));
    }
    let brain = match path_ref {
        Some(path_id) => ambition_entity_catalog::placements::CharacterBrain::Patrol {
            path_id: Some(path_id),
        },
        None if authored_brain.is_empty() => {
            ambition_entity_catalog::placements::CharacterBrain::Passive
        }
        None => parse_enemy_brain(authored_brain),
    };
    let (id, name, aabb) = authored_triple(entity, name, min, size);
    let character_id = field_string(entity, "character_id")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            format!(
                "EnemySpawn `{name}` authors no `character_id`. A placement states                  which creature it places; the display name is a label, and using                  it was a coincidence the engine acted on."
            )
        })?;
    let mut payload = ambition_platformer2d_world::rooms::EnemySpawnSpec::new(brain, character_id);
    // Initial facing is placement context: two instances of the same character
    // can enter a room facing opposite ways. Missing or blank keeps the default
    // (`Right` / +1). A misspelling is refused.
    if let Some(facing) = field_string(entity, "facing") {
        match facing.trim() {
            "" | "Right" => {}
            "Left" => payload.facing = ambition_platformer2d_world::rooms::SpawnFacing::Left,
            other => {
                return Err(format!(
                    "EnemySpawn `{name}` authors facing `{other}`, which is not one of Left / Right"
                ))
            }
        }
    }
    // Where the body starts against the ground is placement context: a
    // placement that says nothing lets its character decide (`Auto`).
    if let Some(grounding) = field_string(entity, "grounding") {
        use ambition_platformer2d_world::rooms::SpawnGrounding;
        payload.grounding = match grounding.trim() {
            "" | "Auto" => SpawnGrounding::Auto,
            "Ground" => SpawnGrounding::Ground,
            "Exact" => SpawnGrounding::Exact,
            "Ceiling" => SpawnGrounding::Ceiling,
            other => {
                return Err(format!(
                    "EnemySpawn `{name}` authors grounding `{other}`, which is not one of Auto / Ground / Exact / Ceiling"
                ))
            }
        };
    }
    // The depth plane is placement context too: one character can be scenery
    // behind one fight and a body you talk to in another room.
    payload.plane = spawn_plane(entity, "depth_plane", "EnemySpawn", &name)?;
    // Respawn policy for this placement, when it has one (ADR 0022). A migrated
    // character has no archetype row to inherit from, and the same creature can
    // be permanent in a story room and repopulating in a corridor.
    if let Some(respawn) = field_string(entity, "respawn") {
        match parse_respawn_policy(respawn.trim()) {
            Some(policy) => payload.respawn = Some(policy),
            // Refuse a misspelled policy. Falling back to the archetype's policy would
            // look the same as authoring nothing.
            None if !respawn.trim().is_empty() => {
                return Err(format!(
                    "EnemySpawn `{name}` authors respawn `{}`, which is not one of \
                     DeadStaysDead / OnRoomReenter / OnRest / InPlace(seconds)",
                    respawn.trim()
                ))
            }
            None => {}
        }
    }
    // Hostility is authored here, not inherited from a creature.
    if let Some(disposition) = field_string(entity, "disposition") {
        match disposition.trim() {
            "" => {}
            "Hostile" => {
                payload.disposition =
                    Some(ambition_entity_catalog::placements::SpawnDisposition::Hostile)
            }
            "Peaceful" => {
                payload.disposition =
                    Some(ambition_entity_catalog::placements::SpawnDisposition::Peaceful)
            }
            other => {
                return Err(format!(
                    "EnemySpawn `{name}` authors disposition `{other}`, which is \
                     not one of Hostile / Peaceful"
                ))
            }
        }
    }
    // Brain override, when this placement wants a policy other than the
    // character's own. See `EnemySpawnSpec::brain_profile`: the same body can be a
    // patroller in one corridor and a door guard in the next.
    //
    // Provider-relative, like other authored profile references: a level author
    // writes `medium_striker`, not `ambition::medium_striker`.
    if let Some(profile) = field_string(entity, "brain_profile") {
        let profile = profile.trim();
        if !profile.is_empty() {
            payload.brain_profile = Some(ambition_entity_catalog::BrainProfileRef::new(profile));
        }
    }
    // What this one leaves where it is defeated. A flag has no picture to
    // fall as, so it is refused here.
    payload.reward = match authored_reward(entity, "EnemySpawn", &name)? {
        Some(ambition_platformer2d_world::rooms::PickupKind::StoryFlag { .. }) => {
            return Err(format!("EnemySpawn `{name}` authors a flag as its reward; a defeated enemy leaves item:<id> / currency:<amount> / health:<amount>"));
        }
        reward => reward,
    };
    let mut emission = RoomEmission::enemy_spawn(
        ambition_platformer2d_world::rooms::Authored::new(id.clone(), name, aabb, payload),
    );
    // ADR 0020: a rider EnemySpawn with a `mounted_on` entity-ref emits a mount
    // link `(rider_id, mount_id)`. The ref stores the mount's LDtk `iid`. Linked
    // pairs have no explicit `id`, so the mount's `FeatureId` equals its `iid`.
    if let Some(mount_id) = field_entity_ref(entity, "mounted_on") {
        emission.mount_links.push((id, mount_id));
    }
    Ok(emission)
}

/// Parse an authored respawn policy. The vocabulary is the engine's
/// [`RespawnPolicy`](ambition_entity_catalog::placements::RespawnPolicy), spelled
/// as a level author would write it in an LDtk string field.
pub(super) fn parse_respawn_policy(text: &str) -> Option<ambition_entity_catalog::placements::RespawnPolicy> {
    use ambition_entity_catalog::placements::RespawnPolicy;
    match text {
        "" => None,
        "DeadStaysDead" => Some(RespawnPolicy::DeadStaysDead),
        "OnRoomReenter" => Some(RespawnPolicy::OnRoomReenter),
        "OnRest" => Some(RespawnPolicy::OnRest),
        other => other
            .strip_prefix("InPlace(")
            .and_then(|rest| rest.strip_suffix(')'))
            .and_then(|seconds| seconds.trim().parse::<f32>().ok())
            .map(RespawnPolicy::InPlace),
    }
}

pub(super) fn convert_boss_spawn(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let brain =
        parse_boss_brain(&field_string(entity, "brain").unwrap_or_else(|| "Dormant".to_string()));
    let (_iid, name, aabb) = authored_triple(entity, name, min, size);
    // The authored encounter id is the placement's id, not a separate field.
    // Boss progress is keyed only by stable authored encounter/placement ids
    // (maintainer ruling, question 57), and `boss.cleared(id)` asks about this
    // encounter. The durable record is written under this id
    // (`boss_encounter/src/systems.rs`), and a Yarn author can only type a name
    // they know, so the id must be the authored one, not the LDtk iid.
    //
    // Resolve it here so there is one authority: the save key, `FeatureId`, the
    // duplicate-id check, and mount links all read this `id`. An unauthored
    // placement falls back to the iid.
    //
    // Do not derive the id from the level identifier: a save key would then
    // change when the level is renamed.
    let id = crate::fields::boss_placement_id(entity);
    let mut spec = ambition_platformer2d_world::rooms::BossSpawnSpec::from(brain);
    // A boss that rises when another falls (the Inugami out of Wolfenstein)
    // carries a `wakes_after` entity-ref to that BossSpawn. The area resolves
    // the iid to the predecessor's placement id.
    spec.wakes_after = field_entity_ref(entity, "wakes_after");
    // A boss that is in its room only while a world flag says so (the car of a
    // game show, in the closet of the door that hid it, once it is won).
    if let Some(text) = field_text(entity, "present_when") {
        let condition = ambition_platformer2d_world::placements::PresenceCondition::parse(&text)
            .map_err(|error| format!("BossSpawn `present_when`: {error}"))?;
        spec.present_when = Some(condition);
    }
    // A boss that sleeps until a world flag says so: its reveal plays first.
    if let Some(text) = field_text(entity, "wakes_when") {
        let condition = ambition_platformer2d_world::placements::PresenceCondition::parse(&text)
            .map_err(|error| format!("BossSpawn `wakes_when`: {error}"))?;
        spec.wakes_when = Some(condition);
    }
    // A boss that arrives during a scene, behind the playable plane.
    spec.arrives_in = spawn_plane(entity, "arrives_in", "BossSpawn", &id)?;
    // A boss that comes back when Scout rests. The other policies of an enemy
    // have no meaning here: a boss's defeat is always in the save.
    if let Some(text) = field_text(entity, "respawn") {
        use ambition_entity_catalog::placements::RespawnPolicy;
        spec.respawn = match parse_respawn_policy(&text) {
            Some(policy @ (RespawnPolicy::DeadStaysDead | RespawnPolicy::OnRest)) => policy,
            _ => return Err(format!("BossSpawn `respawn`: `{text}` is not DeadStaysDead or OnRest")),
        };
    }
    // A body it fights beside and conducts (a member of its encounter): not
    // a mount, nothing carries or steers it.
    spec.fights_beside = field_entity_ref(entity, "fights_beside");
    let mut emission = RoomEmission::boss_spawn(ambition_platformer2d_world::rooms::Authored::new(
        id.clone(),
        name,
        aabb,
        spec,
    ));
    // ADR 0020 (G4): a boss authored as a mount rider (GNU-ton on his
    // `giant_gnu`) carries a `mounted_on` EntityRef, as a rider `EnemySpawn` does
    // (see `convert_enemy_spawn`). `spawn_boss` attaches the boss's `CanPilot`.
    // The planned `ambition.mount` relation installs the `RidingOn`/`MountSlot`
    // link from this `(rider, mount)` pair, matching the mount's `FeatureId`
    // (== its `iid`).
    if let Some(mount_id) = field_entity_ref(entity, "mounted_on") {
        emission.mount_links.push((id, mount_id));
    }
    Ok(emission)
}

/// A label with no text is a mark: a place that a routine or a script names.
pub(super) fn convert_debug_label(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let pos = min + size * 0.5;
    let aabb = ae::Aabb::new(pos, ae::Vec2::splat(1.0));
    let label = ambition_platformer2d_world::debug_label::DebugLabel::new(
        field_string(entity, "text").unwrap_or_default(),
        pos,
        parse_debug_label_kind(
            &field_string(entity, "category").unwrap_or_else(|| "Custom".to_string()),
        ),
    );
    Ok(RoomEmission::debug_label(
        ambition_platformer2d_world::rooms::Authored::new(entity.iid.clone(), name, aabb, label),
    ))
}

/// A sustained sound uses the center of the source box.
pub(super) fn convert_sound_source(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let cue = field_string(entity, "cue").filter(|v| !v.trim().is_empty())
        .ok_or_else(|| format!("SoundSource '{name}' needs a cue"))?;
    let full = field_f32(entity, "full").unwrap_or(96.);
    let silent = field_f32(entity, "silent").unwrap_or(640.);
    let gain = field_f32(entity, "gain").unwrap_or(1.);
    if !(full >= 0. && silent > full && silent.is_finite() && (0.0..=1.0).contains(&gain)) {
        return Err(format!("SoundSource '{name}' needs 0 <= full < silent and gain in 0..1"));
    }
    Ok(RoomEmission {
        sounds: vec![ambition_platformer2d_world::rooms::Authored::new(
            entity.iid.clone(), name, ae::Aabb::new(min + size * 0.5, size * 0.5),
            ambition_platformer2d_world::sound_source::SoundSource { cue, full, silent, gain },
        )],
        ..RoomEmission::default()
    })
}

/// A lamp (`LightSource`): `radius` (0 or absent: the larger side of its box),
/// `color` (`#rrggbb`; empty or absent: a warm lamp) and `intensity` (0 to 1, default
/// 1). Its middle is the light's.
pub(super) fn convert_light_source(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let pos = min + size * 0.5;
    let color = match field_string(entity, "color").filter(|hex| !hex.is_empty()) {
        None => [1.0, 0.78, 0.5],
        Some(hex) => parse_hex_color(&hex).ok_or_else(|| format!("LightSource '{name}': color '{hex}' is not #rrggbb"))?,
    };
    let light = ambition_platformer2d_world::light_source::LightSource {
        position: pos,
        radius: field_f32(entity, "radius").filter(|r| *r > 0.0).unwrap_or(size.x.max(size.y)),
        color,
        intensity: field_f32(entity, "intensity").unwrap_or(1.0).clamp(0.0, 1.0),
    };
    Ok(RoomEmission {
        lights: vec![ambition_platformer2d_world::rooms::Authored::new(
            entity.iid.clone(),
            name,
            ae::Aabb::new(pos, ae::Vec2::splat(1.0)),
            light,
        )],
        ..RoomEmission::default()
    })
}

/// `#rrggbb` as linear colour.
fn parse_hex_color(hex: &str) -> Option<[f32; 3]> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok().map(|v| {
        let c = f32::from(v) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    });
    Some([channel(0)?, channel(2)?, channel(4)?])
}

pub(super) fn convert_water_volume(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, _name, min, size) = ctx.parts();
    // Entity water goes into the same `World::water_regions` list as IntGrid
    // Water cells. Use it for irregular pools that the per-cell layer cannot shape.
    let mut spec = ae::WaterVolumeSpec::default();
    if let Some(value) = field_f32(entity, "gravity_scale") {
        spec.gravity_scale = value;
    }
    if let Some(value) = field_f32(entity, "drag") {
        spec.drag = value;
    }
    if let Some(value) = field_f32(entity, "max_fall_speed") {
        spec.max_fall_speed = value;
    }
    if let Some(value) = field_f32(entity, "swim_up_impulse") {
        spec.swim_up_impulse = value;
    }
    // Entity water defaults to Clear. The IntGrid Water layer is the canonical
    // path for other kinds. To add Murky here, add a `kind` field with
    // `register_ldtk_entity_def.py` and route it here.
    Ok(RoomEmission::water_region(ae::WaterRegion::new(
        object_aabb(min, size),
        ae::WaterKind::Clear,
        spec,
    )))
}

pub(super) fn convert_moving_platform(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    // LDtk entity bounds give the platform size and, for sweep mode, the start
    // AABB. When `path_id` is authored, the platform follows that
    // active-area-local `KinematicPathSpec` and starts at its first point.
    let start_pos = min + size * 0.5;
    // Give the engine only what the author wrote (`None` for an unset field). The
    // engine selects the motion and owns the defaults.
    //
    // `sweep_dx` and `loop_dy` are deltas, so they take no level offset.
    // `loop_min_y` is a position, so it takes the offset (see
    // `LdtkEntityCtx::offset`). Without it the anchor is wrong by the level's
    // offset, which is not visible in a level at the origin.
    let motion = ambition_platformer2d_world::platforms::AuthoredPlatformMotion {
        sweep_dx: field_f32(entity, "sweep_dx"),
        speed: field_f32(entity, "speed"),
        path_id: field_string(entity, "path_id"),
        loop_dy: field_f32(entity, "loop_dy"),
        loop_anchor_y: field_f32(entity, "loop_min_y").map(|y| y + ctx.offset.y),
        loop_dx: field_f32(entity, "loop_dx"),
        loop_anchor_x: field_f32(entity, "loop_min_x").map(|x| x + ctx.offset.x),
        bob: field_f32(entity, "bob"),
        lift_dy: field_f32(entity, "lift_dy"),
        lift_called: field_bool(entity, "lift_called"),
    }
    .classify()?;
    // What it is drawn as: a registered prop sheet (`burning_flying_shark`).
    let visual = field_string(entity, "visual")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    Ok(RoomEmission::moving_platform(
        ambition_platformer2d_world::platforms::MovingPlatformSpec::new(
            // Read the authored `id` first and fall back to the iid, as `LoadingZone`,
            // `CameraZone`, `Portal`, and `ShrineSpawn` do. A room needs a stable id to
            // address a platform; the name is presentation only (`FeatureName`) and must
            // not key gameplay.
            field_string(entity, "id").unwrap_or_else(|| entity.iid.clone()),
            name,
            start_pos,
            size,
            motion,
        )
        .with_visual(visual)
        .with_one_way(field_bool(entity, "one_way").unwrap_or(false))
        .with_line(plank_turn(entity)?)
        .with_stands_up(
            field_text(entity, "stands_up").map(|text| ambition_platformer2d_world::platforms::StandsUp::parse(&text)).transpose()?,
        ),
    ))
}

/// A plank platform (`line: true`): a line across the box's width, which
/// turns by `spin` (degrees a second) or swings `swing` degrees each way once
/// every `swing_period` seconds (default 3).
fn plank_turn(entity: &LdtkEntityInstance) -> Result<Option<ambition_platformer2d_world::platforms::PlatformTurn>, String> {
    use ambition_platformer2d_world::platforms::PlatformTurn;
    let (spin, swing) = (field_f32(entity, "spin").filter(|v| *v != 0.0), field_f32(entity, "swing").filter(|v| *v != 0.0));
    if !field_bool(entity, "line").unwrap_or(false) {
        if spin.is_some() || swing.is_some() {
            return Err("a MovingPlatform turns only as a line: set `line: true`".to_string());
        }
        return Ok(None);
    }
    Ok(Some(match (spin, swing) {
        (Some(deg_per_s), None) => PlatformTurn::Spin { deg_per_s },
        (None, Some(deg)) => PlatformTurn::Swing { deg, period_s: field_f32(entity, "swing_period").unwrap_or(3.0) },
        (None, None) => PlatformTurn::Level,
        (Some(_), Some(_)) => return Err("a MovingPlatform spins or swings, not both".to_string()),
    }))
}

/// A part of the room whose ground has its own look. See
/// [`ambition_platformer2d_world::rooms::LookZoneSpec`].
pub(super) fn convert_look_zone(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let terrain = field_string(entity, "terrain")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("LookZone '{name}' names no terrain"))?;
    Ok(RoomEmission {
        look_zones: vec![ambition_platformer2d_world::rooms::LookZoneSpec {
            aabb: object_aabb(min, size),
            terrain,
            bare: field_bool(entity, "bare").unwrap_or(false),
            darkness_pct: field_i32(entity, "darkness").unwrap_or(0).clamp(0, 100) as u8,
            music_track: field_string(entity, "music_track")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
        }],
        ..RoomEmission::default()
    })
}

pub(super) fn convert_camera_zone(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    use ambition_platformer2d_world::rooms::{
        CameraActivationSample, CameraBoundsSpace, CameraComposition, CameraFit,
        CameraRegionSelection, CameraTracking, CameraVisibility,
    };
    let word = |key: &str| {
        field_string(entity, key)
            .unwrap_or_default()
            .to_ascii_lowercase()
    };
    let bounds = |prefix: &str| -> Result<Option<ae::Aabb>, String> {
        if !field_bool(entity, prefix).unwrap_or(false) {
            return Ok(None);
        }
        let number = |name: &str| {
            field_f32(entity, &format!("{prefix}_{name}"))
                .ok_or_else(|| format!("{prefix}_{name} is required"))
        };
        let min = ae::Vec2::new(number("min_x")?, number("min_y")?);
        let max = ae::Vec2::new(number("max_x")?, number("max_y")?);
        let centers = prefix == "view_bounds" && word("bounds_space") == "centers";
        if min.x > max.x || min.y > max.y || (!centers && (min.x == max.x || min.y == max.y)) {
            return Err(format!("{prefix} must have ordered bounds"));
        }
        Ok(Some(ae::Aabb {
            min: min.into(),
            max: max.into(),
        }))
    };
    let composition = CameraComposition {
        bounds_space: match word("bounds_space").as_str() {
            "" | "footprint" => CameraBoundsSpace::Footprint,
            "centers" => CameraBoundsSpace::Centers,
            other => return Err(format!("unknown camera bounds space {other}")),
        },
        bounds: bounds("view_bounds")?,
        transition_bounds: bounds("transition_bounds")?,
        zoom_hz: field_f32(entity, "zoom_hz").filter(|hz| *hz > 0.0),
        transition_seconds: field_f32(entity, "transition_seconds")
            .filter(|seconds| *seconds > 0.0),
        selection: match word("selection").as_str() {
            "" | "exclusive" => CameraRegionSelection::Exclusive,
            "blend_x" => CameraRegionSelection::BlendX,
            "blend_y" => CameraRegionSelection::BlendY,
            "blend_edge" => CameraRegionSelection::BlendEdge,
            other => return Err(format!("unknown camera selection {other}")),
        },
        sample: match word("sample").as_str() {
            "" | "center" => CameraActivationSample::Center,
            "feet" => CameraActivationSample::Feet,
            "full_body" => CameraActivationSample::FullBody,
            other => return Err(format!("unknown camera sample {other}")),
        },
        tracking: match word("tracking").as_str() {
            "" | "follow" => CameraTracking::Follow,
            "grounded" => CameraTracking::Grounded,
            other => return Err(format!("unknown camera tracking {other}")),
        },
        visibility: match word("visibility").as_str() {
            "" | "recover" => CameraVisibility::Recover,
            "preserve_bounds" => CameraVisibility::PreserveBounds,
            other => return Err(format!("unknown camera visibility {other}")),
        },
        fit: match word("fit").as_str() {
            "" | "center" => CameraFit::Center,
            "fit_view" => CameraFit::FitView,
            other => return Err(format!("unknown camera fit {other}")),
        },
        blend_width: field_f32(entity, "blend_width").unwrap_or(128.0),
        enter_margin: field_f32(entity, "enter_margin").unwrap_or(0.0),
        exit_margin: field_f32(entity, "exit_margin").unwrap_or(0.0),
        latched: field_bool(entity, "latched").unwrap_or(false),
        target_x: field_bool(entity, "lock_x")
            .unwrap_or(false)
            .then(|| field_f32(entity, "target_x"))
            .flatten(),
        target_y: field_bool(entity, "lock_y")
            .unwrap_or(false)
            .then(|| field_f32(entity, "target_y"))
            .flatten(),
        allow_look: field_bool(entity, "allow_look").unwrap_or(true),
        cut: field_bool(entity, "cut").unwrap_or(false),
    };
    if composition.blend_width <= 0.0
        || composition.enter_margin < 0.0
        || composition.exit_margin < 0.0
    {
        return Err("camera blend width must be positive and margins must be nonnegative".into());
    }
    Ok(RoomEmission::camera_zone(CameraZoneSpec {
        composition,
        id: field_string(entity, "id").unwrap_or_else(|| entity.iid.clone()),
        name,
        aabb: object_aabb(min, size),
        priority: field_i32(entity, "priority").unwrap_or(0),
        zoom: field_f32(entity, "zoom").or_else(|| field_f32(entity, "camera_zoom")),
        target_offset: ae::Vec2::new(
            field_f32(entity, "target_offset_x").unwrap_or(0.0),
            field_f32(entity, "target_offset_y").unwrap_or(0.0),
        ),
        easing_hz: field_f32(entity, "easing_hz"),
        cinematic_lock: field_bool(entity, "cinematic_lock")
            .or_else(|| field_bool(entity, "lock_to_zone"))
            .unwrap_or(false),
        scroll_policy: ambition_platformer2d_world::rooms::CameraScrollPolicy::from_author_value(
            field_string(entity, "scroll_policy").as_deref(),
        ),
        clamp_mode: CameraClampMode::from_author_value(
            field_string(entity, "clamp_mode").as_deref(),
        ),
    }))
}

/// Convert an LDtk `Switch` entity into a room-owned interaction spec with the
/// wire-format custom payload. The `SwitchFeature` spawn path parses the
/// payload once, so gameplay systems do not see the string form.
pub(super) fn convert_switch(ctx: &LdtkEntityCtx<'_>) -> Result<RoomEmission, String> {
    let (entity, name, min, size) = ctx.parts();
    let id = field_string(entity, "id").unwrap_or_else(|| entity.iid.clone());
    if let Some(dialogue_id) = field_text(entity, "dialogue_id") {
        let talk = ambition_platformer2d_world::rooms::InteractableSpec::new(
            field_string(entity, "prompt").unwrap_or_else(|| "Talk".into()),
            ambition_platformer2d_world::rooms::InteractionKindSpec::Talk { dialogue_id },
        ).on_prop(field_text(entity, "prop"))
         .requiring_facing(field_bool(entity, "requires_facing").unwrap_or(false));
        let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
            id, PlacementSchema::Interactable(talk), object_aabb(min, size),
        );
        record.name = name;
        record.present_when = placement_presence(entity)?;
        return Ok(RoomEmission::placement(record));
    }
    let action = field_string(entity, "action").unwrap_or_else(|| "ResetEncounter".into());
    let target_encounter = field_string(entity, "target_encounter").unwrap_or_default();
    let aabb = object_aabb(min, size);
    let interactable = ambition_platformer2d_world::rooms::InteractableSpec::new(
        field_string(entity, "prompt").unwrap_or_else(|| "Activate".into()),
        ambition_platformer2d_world::rooms::InteractionKindSpec::Custom(format!(
            "switch:{id}:{action}:{target_encounter}"
        )),
    )
    .requiring_facing(field_bool(entity, "requires_facing").unwrap_or(false))
    .on_prop(field_text(entity, "prop"));
    // Use the LDtk field `id` as the authored entity id, so the SwitchRuntime id
    // matches the SwitchActivation id. The iid (for example "Switch-4072") would
    // not match, and switch state updates would do nothing. Keep it before `id`
    // moves into the record: `SwitchActivation` joins on it, and command lines
    // address it.
    let id_for_command = id.clone();
    let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
        id,
        PlacementSchema::Interactable(interactable),
        aabb,
    );
    record.name = name;
    // Not part of `InteractableSpec`: that type is a variant of the closed Tier-0
    // `PlacementSchema`, and only one consumer reads this string.
    let switch_commands = field_string(entity, "on_activate")
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty())
        .map(
            |line| ambition_platformer2d_world::rooms::SwitchCommandSpec {
                switch_id: id_for_command,
                line,
                requires: field_text(entity, "requires"),
                otherwise: field_text(entity, "otherwise"),
            },
        )
        .into_iter()
        .collect();
    Ok(RoomEmission {
        switch_commands,
        ..RoomEmission::placement(record)
    })
}

/// The winding oracle for `SurfaceRamp`.
///
/// `docs/architecture/spatial-model.md` says not to hand-derive the winding per
/// orientation. Instead, a momentum body enters each of the four ramps along
/// the floor at speed and must exit moving up the wall. A sign error makes it
/// launch off or clip.
#[cfg(test)]
mod surface_ramp_winding_oracle;

#[cfg(all(test, feature = "portal_ldtk"))]
mod portal_face_tests {
    use super::*;
    use ambition_platformer2d_world::placements::PlacementRecord;

    fn portal(min: ae::Vec2, size: ae::Vec2, normal: [f32; 2]) -> PlacementRecord {
        PlacementRecord::new(
            "portal",
            PlacementSchema::Portal(ambition_entity_catalog::placements::PortalSchema {
                color: ambition_platformer2d_world::rooms::PortalChannelColorSpec::from_name("purple").unwrap(),
                normal,
                link: None,
                half_length: None,
                convention: Default::default(),
            }),
            ae::aabb_from_min_size(min, size),
        )
    }

    fn center(record: &PlacementRecord) -> ae::Vec2 {
        (record.aabb.min + record.aabb.max) * 0.5
    }

    /// The ways the boxes of `portal_lab` are drawn (measured 2026-10-09):
    /// in the wall, against the wall, and in a floor. Each comes to rest with
    /// its center on the face, and keeps its place along the face. A box in
    /// open air does not move, and a box against a thin wall takes the face
    /// that looks its own way, not the far one.
    #[test]
    fn an_authored_portal_comes_to_rest_on_the_face_of_its_wall() {
        let blocks = vec![
            // A wall whose right face is at x = 1200.
            ae::Block::solid("wall", ae::Vec2::new(1100.0, 400.0), ae::Vec2::new(100.0, 600.0)),
            // A thin wall, 16 px, from x = 2208 to x = 2224.
            ae::Block::solid("thin", ae::Vec2::new(2208.0, 800.0), ae::Vec2::new(16.0, 96.0)),
            // A floor whose top is at y = 896.
            ae::Block::solid("floor", ae::Vec2::new(0.0, 896.0), ae::Vec2::new(3000.0, 160.0)),
        ];
        let mut placements = vec![
            // In the wall: its center is 10 px behind the face.
            portal(ae::Vec2::new(1181.0, 504.0), ae::Vec2::new(18.0, 92.0), [1.0, 0.0]),
            // Against the thin wall, on each side: 8 px in front of the face.
            portal(ae::Vec2::new(2192.0, 816.0), ae::Vec2::new(16.0, 80.0), [-1.0, 0.0]),
            portal(ae::Vec2::new(2224.0, 816.0), ae::Vec2::new(16.0, 80.0), [1.0, 0.0]),
            // In the floor: 4 px in it.
            portal(ae::Vec2::new(254.0, 891.0), ae::Vec2::new(92.0, 18.0), [0.0, -1.0]),
            // In open air.
            portal(ae::Vec2::new(1600.0, 300.0), ae::Vec2::new(18.0, 92.0), [1.0, 0.0]),
        ];
        settle_portals_on_faces(&mut placements, &blocks, &[]);
        let centers: Vec<ae::Vec2> = placements.iter().map(center).collect();
        assert_eq!(centers[0], ae::Vec2::new(1200.0, 550.0));
        assert_eq!(centers[1], ae::Vec2::new(2208.0, 856.0), "the left face of the thin wall");
        assert_eq!(centers[2], ae::Vec2::new(2224.0, 856.0), "the right face of the thin wall, and not the left");
        assert_eq!(centers[3], ae::Vec2::new(300.0, 896.0));
        assert_eq!(centers[4], ae::Vec2::new(1609.0, 346.0), "a portal in open air moved");
        // The box keeps its size: its length is the opening.
        assert_eq!(placements[0].aabb.max - placements[0].aabb.min, ae::Vec2::new(18.0, 92.0));
    }
}
