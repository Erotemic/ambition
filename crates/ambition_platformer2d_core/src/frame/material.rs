//! The physical scale and orientation of canonical body material.

use bevy_math::{DMat2, DVec2, Mat2};

use super::{EnvironmentalProfile, NumericFault, Sim2};
use crate::Vec2;

/// Canonical material axes in the body's current room chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyMaterial {
    scale: f64,
    orthogonal: DMat2,
    profile: EnvironmentalProfile,
}

/// A lossless material record. Integer words give saves exact equality.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct BodyMaterialRecord([u64; 6]);

impl Default for BodyMaterialRecord {
    fn default() -> Self { BodyMaterial::IDENTITY.record() }
}

impl BodyMaterialRecord {
    fn checked(self) -> Result<BodyMaterial, NumericFault> {
        let material = self.try_material()?;
        material.at(Vec2::ZERO)?;
        Ok(material)
    }

    /// Read the material that was validated when this record was made.
    pub fn material(self) -> BodyMaterial {
        self.try_material().expect("a material record has a validated profile")
    }

    fn try_material(self) -> Result<BodyMaterial, NumericFault> {
        let [scale, xx, xy, yx, yy, _] = self.0.map(f64::from_bits);
        let profile = EnvironmentalProfile::from_word(self.0[5]).ok_or(NumericFault::InvalidFrame)?;
        Ok(BodyMaterial { scale, orthogonal: DMat2::from_cols(DVec2::new(xx, xy), DVec2::new(yx, yy)), profile })
    }
}

impl<'de> serde::Deserialize<'de> for BodyMaterialRecord {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Words { Profiled([u64; 6]), Rectangle([u64; 5]) }
        let record = match <Words as serde::Deserialize>::deserialize(reader)? {
            Words::Profiled(words) => Self(words),
            Words::Rectangle([scale, xx, xy, yx, yy]) => Self([scale, xx, xy, yx, yy, 0]),
        };
        record.checked().map_err(|fault| serde::de::Error::custom(format!("invalid body material: {fault:?}")))?;
        Ok(record)
    }
}

impl Default for BodyMaterial {
    fn default() -> Self { Self::IDENTITY }
}

impl BodyMaterial {
    pub const IDENTITY: Self = Self { scale: 1.0, orthogonal: DMat2::IDENTITY, profile: EnvironmentalProfile::Rectangle };

    pub fn new(scale: f32, orthogonal: Mat2) -> Result<Self, NumericFault> {
        let map = Sim2::new(scale, orthogonal, Vec2::ZERO)?;
        Ok(Self::from_linear(map, EnvironmentalProfile::Rectangle))
    }

    pub fn scale(self) -> f32 { self.scale as f32 }

    pub fn is_unit_scale(self) -> bool { self.scale == 1.0 }

    /// This material's scale with canonical orientation: what a probe of the
    /// body's standing experiment keeps of it (its start is aligned).
    pub fn scale_only(self) -> Self { Self { orthogonal: DMat2::IDENTITY, ..self } }

    pub fn profile(self) -> EnvironmentalProfile { self.profile }

    pub fn with_profile(self, profile: EnvironmentalProfile) -> Self { Self { profile, ..self } }

    /// The gravity a body of this material falls by, from its canonical
    /// response `g * r`: `s * max(g * r, 0)`, so a body at any scale crosses
    /// its own height in the same time. Validated before the clamp, so `max`
    /// cannot hide a NaN, and multiplied wide, so an overflow is a fault and
    /// not an infinity. Only the gravity response converts: world forces and
    /// carried acceleration are already world accelerations.
    pub fn gravity_response(self, canonical: f32) -> Result<f32, NumericFault> {
        if !canonical.is_finite() { return Err(NumericFault::NonFinite); }
        let canonical = canonical.max(0.0);
        if self.scale == 1.0 { return Ok(canonical); }
        super::scale_quantity(canonical, self.scale())
    }
    /// A velocity authored in canonical body units, in this body's own:
    /// `s * v`, so an authored lunge carries the body the same number of its
    /// own lengths in the same time at any scale. Converts an authored delta
    /// or target only, never a velocity the body already has. Identity at
    /// scale one; multiplied wide, so an overflow is a fault.
    pub fn body_velocity(self, canonical: Vec2) -> Result<Vec2, NumericFault> {
        Ok(Vec2::new(self.body_rate(canonical.x)?, self.body_rate(canonical.y)?))
    }

    /// A signed speed or acceleration authored in canonical body units, in
    /// this body's own: `s * q`. Unlike [`Self::gravity_response`] it keeps
    /// its sign, for a quantity whose sign is authored (a projectile that
    /// floats up). Identity at scale one; an overflow is a fault.
    pub fn body_rate(self, canonical: f32) -> Result<f32, NumericFault> {
        if !canonical.is_finite() { return Err(NumericFault::NonFinite); }
        if self.scale == 1.0 { return Ok(canonical); }
        super::scale_quantity(canonical, self.scale())
    }
    pub fn orthogonal(self) -> Mat2 { Mat2::from_cols(self.orthogonal.x_axis.as_vec2(), self.orthogonal.y_axis.as_vec2()) }
    pub fn reflected(self) -> bool { self.orthogonal.determinant() < 0.0 }

    pub fn record(self) -> BodyMaterialRecord {
        BodyMaterialRecord([
            self.scale.to_bits(),
            self.orthogonal.x_axis.x.to_bits(),
            self.orthogonal.x_axis.y.to_bits(),
            self.orthogonal.y_axis.x.to_bits(),
            self.orthogonal.y_axis.y.to_bits(),
            self.profile.word(),
        ])
    }

    fn from_linear(map: Sim2, profile: EnvironmentalProfile) -> Self {
        Self { scale: map.scale_wide(), orthogonal: DMat2::from_cols(
            map.direction_wide(DVec2::X), map.direction_wide(DVec2::Y)), profile }
    }

    /// Map a facing sign between canonical x and a reference side.
    /// A perpendicular request cannot be expressed by a facing flip.
    pub fn project_facing(self, facing: f32, reference_side: Vec2) -> f32 {
        let alignment = self.orthogonal.x_axis.dot(reference_side.as_dvec2());
        if facing.abs() <= 0.001 || alignment.abs() <= 0.001 { return 0.0; }
        (f64::from(facing.signum()) * alignment).signum() as f32
    }

    /// Build the map from canonical coordinates into the current room chart.
    pub fn at(self, center: Vec2) -> Result<Sim2, NumericFault> {
        Sim2::from_wide_translation(self.scale, self.orthogonal, center.as_dvec2())
    }

    /// Carry physical scale, rotation and parity into another chart.
    pub fn carried(self, map: Sim2) -> Result<Self, NumericFault> {
        let linear = Sim2::from_wide_translation(map.scale_wide(),
            DMat2::from_cols(map.direction_wide(DVec2::X), map.direction_wide(DVec2::Y)), DVec2::ZERO)?;
        Ok(Self::from_linear(self.at(Vec2::ZERO)?.then(linear)?, self.profile))
    }

    pub fn turned(self, angle: f64) -> Result<Self, NumericFault> {
        if !angle.is_finite() { return Err(NumericFault::NonFinite); }
        Ok(Self::from_linear(Sim2::from_wide_translation(self.scale,
            super::rotation_at(angle) * self.orthogonal, DVec2::ZERO)?, self.profile))
    }

    /// Turn the physical down axis toward a target without changing parity.
    pub fn righting_turn(self, target_down: Vec2, max_step: f64) -> Result<f64, NumericFault> {
        if !target_down.is_finite() || !max_step.is_finite() { return Err(NumericFault::NonFinite); }
        if max_step < 0.0 { return Err(NumericFault::InvalidFrame); }
        let target = target_down.as_dvec2().normalize_or_zero();
        if target == DVec2::ZERO { return Ok(0.0); }
        let down = self.orthogonal.y_axis;
        Ok(down.perp_dot(target).atan2(down.dot(target)).clamp(-max_step, max_step))
    }

    /// Render-space rotation. Physical reflection is a separate projection.
    pub fn render_angle(self) -> f32 {
        self.orthogonal.y_axis.x.atan2(self.orthogonal.y_axis.y) as f32
    }

    /// The axis-aligned envelope is for broad phase queries.
    pub fn half_extent(self, canonical_half: Vec2) -> Vec2 {
        ((self.orthogonal.x_axis.abs() * f64::from(canonical_half.x)
            + self.orthogonal.y_axis.abs() * f64::from(canonical_half.y)) * self.scale).as_vec2()
    }

}

impl crate::snapshot::SnapshotState for BodyMaterial {
    fn encode(&self, out: &mut Vec<u8>) {
        for word in self.record().0 {
            crate::snapshot::put_u64(out, word);
        }
    }

    fn decode(reader: &mut crate::snapshot::Reader<'_>) -> Option<Self> {
        BodyMaterialRecord([reader.u64()?, reader.u64()?, reader.u64()?, reader.u64()?, reader.u64()?, reader.u64()?]).checked().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_reflections_restore_parity_and_keep_scale() {
        let map = Sim2::new(2.0, Mat2::from_cols(-Vec2::X, Vec2::Y), Vec2::ZERO).unwrap();
        let first = BodyMaterial::IDENTITY.carried(map).unwrap();
        assert!(first.reflected());
        let second = first.carried(map).unwrap();
        assert!(!second.reflected());
        assert_eq!(second.scale(), 4.0);
        assert_eq!(second.orthogonal(), Mat2::IDENTITY);
    }

    #[test]
    fn a_carried_material_keeps_the_composed_world_map() {
        let material = BodyMaterial::new(3.0, Mat2::from_angle(0.37)).unwrap();
        let map = Sim2::new(0.5, Mat2::from_cols(Vec2::Y, Vec2::X), Vec2::new(700.0, 25.0)).unwrap();
        let before = material.at(Vec2::new(20.0, 50.0)).unwrap();
        let after = material.carried(map).unwrap()
            .at(map.point(Vec2::new(20.0, 50.0)).unwrap()).unwrap();
        for point in [Vec2::ZERO, Vec2::X, Vec2::new(-10.0, 20.0)] {
            assert!((map.point(before.point(point).unwrap()).unwrap() - after.point(point).unwrap()).length() < 1.0e-4);
        }
    }
}


#[cfg(test)]
mod snapshot_tests {
    use super::*;
    use crate::snapshot::{decode_state, encode_state};

    #[test]
    fn a_profile_follows_material_and_round_trips_through_a_snapshot() {
        use crate::frame::PairedSupport;
        let profile = EnvironmentalProfile::Paired(PairedSupport::new(66, 25, 50).unwrap());
        let material = BodyMaterial::IDENTITY.with_profile(profile);
        let turn = Sim2::new(2.0, Mat2::from_angle(0.4), Vec2::ZERO).unwrap();
        let carried = material.carried(turn).unwrap();
        assert_eq!(carried.scale_only().profile(), profile);
        assert_eq!(decode_state::<BodyMaterial>(&encode_state(&carried)), Some(carried));
        let saved = serde_json::to_string(&carried.record()).unwrap();
        assert_eq!(serde_json::from_str::<BodyMaterialRecord>(&saved).unwrap().material(), carried);
        let rectangular = serde_json::to_string(&material.record().0[..5]).unwrap();
        assert_eq!(serde_json::from_str::<BodyMaterialRecord>(&rectangular).unwrap().material(), BodyMaterial::IDENTITY);
    }

    #[test]
    fn saved_material_keeps_every_bit_and_rejects_invalid_scale_or_axes() {
        for material in [BodyMaterial::IDENTITY,
            BodyMaterial::new(0.5, Mat2::from_angle(0.37) * Mat2::from_cols(-Vec2::X, Vec2::Y)).unwrap()] {
            let record = material.record();
            let saved = serde_json::to_string(&record).unwrap();
            let restored: BodyMaterialRecord = serde_json::from_str(&saved).unwrap();
            assert_eq!(restored, record);
            assert_eq!(encode_state(&restored.material()), encode_state(&material));
        }
        for (index, value) in [(0, 0.0_f64), (0, f64::NAN), (1, 2.0), (2, 1.0)] {
            let mut words = BodyMaterial::IDENTITY.record().0;
            words[index] = value.to_bits();
            let invalid = serde_json::to_string(&words).unwrap();
            assert!(serde_json::from_str::<BodyMaterialRecord>(&invalid).is_err());
        }
    }

    #[test]
    fn material_survives_a_body_snapshot_and_rejects_invalid_scale() {
        let body = crate::BodyKinematics {
            material: BodyMaterial::new(0.25, Mat2::from_cols(Vec2::Y, Vec2::X)).unwrap(),
            ..Default::default()
        };
        let bytes = encode_state(&body);
        assert_eq!(decode_state::<crate::BodyKinematics>(&bytes), Some(body));
        let mut invalid = bytes;
        invalid[28..36].copy_from_slice(&0.0_f64.to_le_bytes());
        assert!(decode_state::<crate::BodyKinematics>(&invalid).is_none());
    }

    #[test]
    fn restoring_material_keeps_every_snapshot_bit() {
        for material in [
            BodyMaterial::IDENTITY,
            BodyMaterial::new(3.0, Mat2::from_angle(0.37)).unwrap(),
            BodyMaterial::new(0.25, Mat2::from_cols(Vec2::Y, Vec2::X)).unwrap(),
        ] {
            let body = crate::BodyKinematics { material, ..Default::default() };
            let saved = encode_state(&body);
            let restored = decode_state::<crate::BodyKinematics>(&saved).unwrap();
            assert_eq!(encode_state(&restored), saved);
        }
    }
}
