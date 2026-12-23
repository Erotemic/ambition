//! Convert level fields and named entity layers into runtime room facts.

use super::super::project::{LdtkLayerInstance, LdtkLevel};

impl LdtkLevel {
    pub(crate) fn raw_active_area(&self) -> Option<String> {
        self.field_string("activeArea")
    }

    pub fn active_area(&self) -> String {
        self.raw_active_area()
            .map(|area| area.trim().to_string())
            .filter(|area| !area.is_empty())
            .unwrap_or_else(|| self.identifier.clone())
    }

    /// Read the optional biome metadata level fields. Empty/None values
    /// stay None so the active-area-merge in `compose_runtime_area`
    /// only takes the first non-empty value per active area.
    pub fn level_metadata(&self) -> ambition_platformer2d_world::rooms::RoomMetadata {
        let take = |name: &str| {
            self.field_string(name)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        };
        let take_count = |name: &str| {
            self.field_i32(name)
                .filter(|value| *value >= 0)
                .map(|value| value as usize)
        };
        // A distance in whole pixels. Zero is valid ("out as soon as you cross my
        // edge"). Negative values are rejected, not clamped: a negative margin
        // would put the out-of-bounds line inside the room.
        let take_px = |name: &str| self.field_i32(name).filter(|px| *px >= 0);
        ambition_platformer2d_world::rooms::RoomMetadata {
            // The area states it, from all of its levels.
            map_origin: None,
            view_frame: None,
            camera_policy: take("camera_policy"),
            biome: take("biome"),
            music_track: take("music_track"),
            fight_music_track: take("fight_music_track"),
            ambient_profile: take("ambient_profile"),
            visual_theme: take("visual_theme"),
            visual_profile: ambition_platformer2d_world::rooms::RoomVisualProfile {
                id: take("visual_profile").or_else(|| take("visual_profile_id")),
                parallax_theme: take("parallax_theme"),
                backdrop: take("backdrop"),
                backdrop_variant_index: take("backdrop_variant_index")
                    .filter(|index| index.bytes().all(|byte| byte.is_ascii_digit())),
                backdrop_layers: ambition_platformer2d_world::rooms::BackdropLayers {
                    sky: take("backdrop_sky"),
                    far_backplate: take("backdrop_far_backplate"),
                    near_background: take("backdrop_near_background"),
                    foreground_atmosphere: take("backdrop_foreground_atmosphere"),
                    foreground: take("backdrop_foreground"),
                },
                palette: take("palette"),
                lighting_hint: take("lighting_hint"),
                foreground_treatment: take("foreground_treatment"),
                sky_scroll_px_s: self.field_i32("sky_scroll").filter(|px_s| *px_s != 0),
                // A percent: out of range is clamped, not refused, as a slider is.
                darkness_pct: self.field_i32("darkness").filter(|pct| *pct > 0).map(|pct| pct.min(100) as u8),
                unaided_light_radius: self.field_i32("unaided_light_radius").and_then(|px| u32::try_from(px).ok()),
                ambient: take("ambient"),
                scatter_decor: self.field_bool("scatter_decor"),
            },
            nameplate_policy: ambition_platformer2d_world::rooms::RoomNameplatePolicy {
                full_opacity_count: take_count("nameplate_full_opacity_count"),
                fade_out_count: take_count("nameplate_fade_out_count"),
                // Not an LDtk field yet: only rooms with a cast need it, and those
                // are declared in Rust.
                label_driven_bodies: None,
            },
            gallery: self.field_bool("gallery").unwrap_or(false),
            practice: self.field_bool("practice").unwrap_or(false),
            dangerous: self.field_bool("dangerous").unwrap_or(false),
            mode: take("mode"),
            fall_out_margin: take_px("fall_out_margin"),
            side_out_margin: take_px("side_out_margin"),
            rise_out_margin: take_px("rise_out_margin"),
            // Where finishing this level leads. An empty string is the same
            // answer as an unset field — "no successor, loop in place" — which
            // is why it goes through `take` rather than `field_string`: an
            // author who clears the box in the editor means it.
            next_room: take("next_room"),
            entry_cutscene: take("entry_cutscene"),
            while_live: take("while_live"),
            while_live_when: take("while_live_when"),
            title: take("title"),
            fall_rescue: take("fall_rescue"),
            boss_reward_drop: take("boss_reward_drop"),
            withheld_verbs: take("withheld_verbs"),
        }
    }

    pub fn ambition_layer(&self) -> Option<&LdtkLayerInstance> {
        self.layer_instances
            .iter()
            .find(|layer| layer.identifier == super::super::intgrid::AMBITION_LAYER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_darkness_reads_the_unaided_radius_including_zero() {
        let level: LdtkLevel = serde_json::from_value(serde_json::json!({
            "identifier": "blackout", "iid": "fixture", "worldX": 0, "worldY": 0,
            "pxWid": 640, "pxHei": 360,
            "fieldInstances": [
                {"__identifier": "darkness", "__value": 100},
                {"__identifier": "unaided_light_radius", "__value": 0}
            ]
        })).unwrap();
        let profile = level.level_metadata().visual_profile;
        assert_eq!(profile.darkness_pct, Some(100));
        assert_eq!(profile.unaided_light_radius, Some(0));
    }

    #[test]
    fn level_fields_select_individual_backdrop_sources() {
        let level: LdtkLevel = serde_json::from_value(serde_json::json!({
            "identifier": "forest_room", "iid": "fixture", "worldX": 0, "worldY": 0,
            "pxWid": 640, "pxHei": 360,
            "fieldInstances": [
                {"__identifier": "parallax_theme", "__value": "forest"},
                {"__identifier": "backdrop", "__value": "forest_shrine"},
                {"__identifier": "backdrop_variant_index", "__value": " 7 "},
                {"__identifier": "backdrop_near_background", "__value": "forest_bamboo_culms"},
                {"__identifier": "backdrop_foreground", "__value": "none"},
                {"__identifier": "backdrop_sky", "__value": " "}
            ]
        })).unwrap();
        let profile = level.level_metadata().visual_profile;
        assert_eq!(profile.backdrop.as_deref(), Some("forest_shrine"));
        assert_eq!(profile.backdrop_variant_index.as_deref(), Some("7"));
        assert_eq!(profile.backdrop_layers.near_background.as_deref(), Some("forest_bamboo_culms"));
        assert_eq!(profile.backdrop_layers.foreground.as_deref(), Some("none"));
        assert_eq!(profile.backdrop_layers.sky, None);
    }
}
