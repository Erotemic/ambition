//! Ambition's prop sheets (the pack's `data/prop_sheets/`) and its
//! platform looks (`data/platform_looks.ron`).
//!
//! A row is keyed by the `kind` a room's prop names (the Noodly Temple's keys
//! and doors, the Math town's fronts, the primeval palm, the Mockingbird's
//! shark), and loads that sheet with the rest of the art. This registers the
//! rows into the App's [`PropSheets`]; a content reload restates Ambition's
//! rows and loads their sheets again (`reload::publish_prop_sheets`). A look
//! says how a moving platform drawn as one of those sheets (the shark, the
//! intro's cart) is laid on its platform; the renderer reads the looks each
//! frame, and a reload restates them (`reload::publish_platform_looks`).

use ambition_sprite_sheet::prop_sheets::PropSheetsAppExt;
#[cfg(feature = "render")]
use ambition_render::rendering::moving_platforms::PlatformLooksAppExt;
use bevy::prelude::App;

#[cfg(test)]
use ambition_sprite_sheet::prop_sheets::PropSheets;

/// Register every prop sheet and platform look the selected pack states.
pub(super) fn register(app: &mut App) {
    let pack = crate::pack::select(app.world_mut());
    let rows = ambition_sprite_sheet::prop_sheets::lowered_prop_sheets(&pack).cloned().unwrap_or_default();
    app.register_prop_sheet_rows(crate::AMBITION_CONTENT_PROVIDER, &rows);
    // The looks are the renderer's to read; without it there is no reader.
    #[cfg(feature = "render")]
    {
        let looks = ambition_sprite_sheet::prop_sheets::lowered_platform_looks(&pack).cloned().unwrap_or_default();
        app.state_platform_looks(crate::AMBITION_CONTENT_PROVIDER, &looks);
    }
}

/// Play the sound on the press. Loading the saved position is silent.
pub(crate) fn sound_controls(
    mut presses: ambition_platformer2d::engine_core::replay_messages::ReplayMessageReader<ambition_platformer2d_interaction::switches::SwitchActivated>,
    rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs,
    sheets: bevy::prelude::Res<ambition_sprite_sheet::prop_sheets::PropSheets>,
    mut sound: Option<ambition_sfx::SfxWriter>,
) {
    let Some(sound) = sound.as_mut() else { return };
    for press in presses.read() {
        let Some(room) = press.room.or_else(|| rooms.live().sole()) else { continue };
        let Some(definition) = rooms.definition_in(room) else { continue };
        let here = definition.spec().props.iter().filter(|prop| prop.holds(press.pos)).map(|prop| prop.kind.as_str());
        let Some(cue) = sheets.control_among(here).and_then(|control| control.cue.as_deref()) else {
            continue;
        };
        sound.in_space(ambition_vfx::sfx_space(Some(room))).write(ambition_sfx::SfxMessage::Play {
            id: ambition_sfx::SfxId::new(cue),
            emitter: press.pos.into(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_sprite_sheet::prop_sheets::PropSheetSource;
    use ambition_sprite_sheet::prop_sheets::lowered_prop_sheets;

    fn source_of<'a>(sheets: &'a PropSheets, kind: &str) -> Option<&'a PropSheetSource> {
        sheets.iter().find(|(known, _)| *known == kind).map(|(_, source)| source)
    }

    fn tuning_of(sheets: &PropSheets, kind: &str) -> Option<ambition_sprite_sheet::character::SheetTuning> {
        source_of(sheets, kind).map(|source| source.tuning)
    }

    /// The prop sheets are the pack's rows: the App registers each row the
    /// file states with its tuning, an edit is the lowered row, and a row the
    /// loader cannot draw is refused at admission with its kind named.
    #[test]
    fn the_prop_sheets_are_the_packs_rows() {
    let sprite_content = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let mut app = App::new();
        register(&mut app);
        let sheets = app.world().resource::<PropSheets>();
        let shipped = lowered_prop_sheets(crate::pack::shipped()).expect("the pack states its prop sheets");
        // Every unpublished sheet at once, so one publish fixes them all.
        let mut unpublished = Vec::new();
        for (kind, row) in shipped {
            let source = source_of(sheets, kind).unwrap_or_else(|| panic!("`{kind}` is not registered"));
            assert_eq!((source.target.as_str(), source.tuning, source.packed, source.repeat_width), (row.target(kind), row.tuning(), row.packed, row.repeat_width), "`{kind}` is registered as the file states it");
            // A row names a published record with an idle row, and its page.
            let Some(spec) = ambition_sprite_sheet::character::try_load_spec_for_target(&sprite_content, &source.target, &source.tuning) else {
                unpublished.push(source.target.clone());
                continue;
            };
            assert!(!spec.page_images.is_empty(), "`{kind}`'s sheet names no page");
        }
        assert!(unpublished.is_empty(), "rows name sheets that are not published: {}", unpublished.join(" "));
        assert_eq!(sheets.iter().count(), shipped.len(), "no prop sheet but the pack's");

        let row = r#""temple_key_pesto": (scale: 1.4),"#;
        let with = |replacement: &'static str| {
            crate::pack::compile_pack_with(move |path, text| {
                if path != "data/prop_sheets/temple.ron" {
                    return text;
                }
                assert_eq!(text.matches(row).count(), 1, "the probe edits one row");
                text.replace(row, replacement)
            })
        };
        let edited = with(r#""temple_key_pesto": (scale: 2.0),"#).expect("an edited row compiles");
        assert_eq!(lowered_prop_sheets(&edited).expect("the edited pack lowers its rows")["temple_key_pesto"].scale, 2.0);
        let refused = format!("{:?}", with(r#""temple_key_pesto": (scale: 0.0),"#).expect_err("a sheet drawn at no size"));
        assert!(refused.contains("`temple_key_pesto.scale` is 0"), "{refused}");
    }

    /// A reload restates Ambition's rows and refuses another provider's kind.
    #[test]
    fn a_reload_restates_ambitions_prop_sheets_and_no_other_providers() {
        let mut app = App::new();
        register(&mut app);
        app.register_prop_sheet(
            "super_mary_o_lift",
            PropSheetSource { world_provider: None, target: "super_mary_o_lift".into(), tuning: Default::default(), packed: false, resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None },
        );
        let mut next = lowered_prop_sheets(crate::pack::shipped()).cloned().unwrap();
        next.remove("coconut_palm");
        let mut sheets = app.world_mut().resource_mut::<PropSheets>();
        let dropped = sheets.state(crate::AMBITION_CONTENT_PROVIDER, &next).expect("Ambition's own kinds");
        assert_eq!(dropped, ["coconut_palm"]);
        assert!(tuning_of(&sheets, "coconut_palm").is_none() && sheets.iter().any(|(kind, _)| kind == "super_mary_o_lift"));
        next.insert("super_mary_o_lift".into(), ambition_sprite_sheet::prop_sheets::AuthoredPropSheet { scale: 1.0, frame_sample_inset: 0, sheet: None, packed: false, resident: false, backdrop: false, sign_ink: None, integrated_control: None, over: ambition_sprite_sheet::prop_sheets::PropOver::Nothing, repeat_width: None, sways: 0.0, chalk: None, light: None, cover: None });
        assert!(sheets.state(crate::AMBITION_CONTENT_PROVIDER, &next).is_err(), "another provider's kind");
    }

    /// The platform looks are the pack's rows: the App registers each look
    /// the file states, an edit is the lowered look, and a look outside its
    /// frame is refused at admission with its kind named.
    #[test]
    fn the_platform_looks_are_the_packs_rows() {
        use ambition_render::rendering::moving_platforms::PlatformLooks;
        use ambition_sprite_sheet::prop_sheets::lowered_platform_looks;
        let mut app = App::new();
        register(&mut app);
        let shipped = lowered_platform_looks(crate::pack::shipped()).expect("the pack states its platform looks");
        let looks = &app.world().resource::<PlatformLooks>().0;
        for (kind, look) in shipped {
            assert_eq!(looks.get(kind), Some(look), "`{kind}` is registered as the file states it");
        }
        assert_eq!(looks.len(), shipped.len(), "no look but the pack's");

        let top = "span_px: (40.0, 176.0), top_px: 60.0)";
        let with = |replacement: &'static str| {
            crate::pack::compile_pack_with(move |path, text| {
                if path != "data/platform_looks.ron" {
                    return text;
                }
                assert_eq!(text.matches(top).count(), 1, "the probe edits the shark's look");
                text.replace(top, replacement)
            })
        };
        let edited = with("span_px: (40.0, 176.0), top_px: 58.0)").expect("an edited look compiles");
        assert_eq!(lowered_platform_looks(&edited).expect("the edited pack lowers its looks")["burning_flying_shark"].top_px, 58.0);
        let refused = format!("{:?}", with("span_px: (40.0, 300.0), top_px: 60.0)").expect_err("a span wider than the frame"));
        assert!(refused.contains("`burning_flying_shark.span_px`"), "{refused}");
    }

    /// A reload restates Ambition's looks and refuses another provider's
    /// kind.
    #[test]
    fn a_reload_restates_ambitions_platform_looks_and_no_other_providers() {
        use ambition_render::rendering::moving_platforms::PlatformLooks;
        use ambition_sprite_sheet::prop_sheets::lowered_platform_looks;
        let mut app = App::new();
        register(&mut app);
        let lift = lowered_platform_looks(crate::pack::shipped()).unwrap()["burning_flying_shark"].clone();
        app.register_platform_look("super_mary_o_lift", lift.clone());
        let mut next = lowered_platform_looks(crate::pack::shipped()).cloned().unwrap();
        next.remove("intro_cart_ramp");
        let mut looks = app.world_mut().resource_mut::<PlatformLooks>();
        looks.state(crate::AMBITION_CONTENT_PROVIDER, &next).expect("Ambition's own kinds");
        assert!(!looks.0.contains_key("intro_cart_ramp") && looks.0.contains_key("super_mary_o_lift"));
        next.insert("super_mary_o_lift".into(), lift);
        assert!(looks.state(crate::AMBITION_CONTENT_PROVIDER, &next).is_err(), "another provider's kind");
    }
}
