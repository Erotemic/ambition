use ambition_platformer2d_core as ae;
use ambition_platformer2d_world::rooms::PropSpec;

use super::super::terrain::TERRAIN_FLOOR;

/// The source and the two base points in the upright placement box.
#[derive(Clone, Debug)]
pub struct PropGrounding {
    surface: String,
    base: [ae::Vec2; 2],
}

impl PropGrounding {
    pub(super) fn parse(surface: Option<String>, base: Option<String>) -> Result<Option<Self>, String> {
        if surface.is_none() && base.is_none() {
            return Ok(None);
        }
        let base = match base {
            Some(base) => {
                let invalid = || String::from("support_base requires two left-to-right x,y points in 0..1, separated by ';'");
                let (left, right) = base.split_once(';').ok_or_else(invalid)?;
                let point = |text: &str| -> Option<ae::Vec2> {
                    let (x, y) = text.split_once(',')?;
                    let x: f32 = x.trim().parse().ok()?;
                    let y: f32 = y.trim().parse().ok()?;
                    ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some(ae::Vec2::new(x, y))
                };
                let (left, right) = (point(left).ok_or_else(invalid)?, point(right).ok_or_else(invalid)?);
                if left.x >= right.x {
                    return Err(invalid());
                }
                [left, right]
            }
            None => [ae::Vec2::Y, ae::Vec2::ONE],
        };
        Ok(Some(Self { surface: surface.unwrap_or_else(|| TERRAIN_FLOOR.into()), base }))
    }

    pub(super) fn fit(&self, prop: &mut PropSpec, world: &ae::World) -> Result<(), String> {
        if !prop.size.is_finite() || prop.size.min_element() <= 0.0 {
            return Err("a supported prop requires a positive box size".into());
        }
        let [left, right] = self.base.map(|point| (point - ae::Vec2::splat(0.5)) * prop.size);
        let middle = (left + right) * 0.5;
        let width = left.distance(right);
        if width == 0.0 {
            return Err("support_base must span two distinct points".into());
        }
        let mark = prop.pos + middle;
        let painted;
        let source = if self.surface == TERRAIN_FLOOR {
            painted = super::painted_floor_under(world, mark.x, mark.y - 4.0)
                .ok_or_else(|| format!("no painted floor below the support mark at {mark}"))?;
            painted.as_str()
        } else {
            self.surface.as_str()
        };
        let mut named = world.chains.iter().filter(|chain| chain.name == source);
        let chain = named.next().ok_or_else(|| format!("support_surface `{source}` does not name a surface"))?;
        if named.next().is_some() {
            return Err(format!("support_surface `{source}` names more than one surface"));
        }
        if chain.moves() {
            return Err(format!("support_surface `{source}` moves"));
        }
        let mut seats = (0..chain.segment_count()).filter_map(|index| {
            let (a, b) = chain.segment(index);
            let tangent = chain.tangent(index);
            if tangent.x <= 0.0 || chain.segment_depth(index) != 0 {
                return None;
            }
            let along = (mark.x - a.x) / tangent.x;
            let half = width * 0.5;
            (along >= half && along + half <= a.distance(b)).then_some((a + tangent * along, tangent))
        });
        let (seat, tangent) = seats.next().ok_or_else(|| format!(
            "support_surface `{source}` has no upward segment that fits the entire base at x={}", mark.x))?;
        if seats.next().is_some() {
            return Err(format!("support_surface `{source}` has more than one fitting segment at x={}", mark.x));
        }
        let angle = tangent.to_angle() - (right - left).to_angle();
        prop.rotation_radians = angle;
        prop.pos = seat - ae::Vec2::from_angle(angle).rotate(middle);
        Ok(())
    }
}
