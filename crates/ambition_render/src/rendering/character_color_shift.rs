//! A look's authored colours: the catalog's `color_shift` on the body that
//! wears it.
//!
//! A body wearing a look (its skin, else its character) whose catalog row names
//! a `color_shift` carries that [`CharacterColorShift`]; another look takes it
//! off. A part-drawn body with a shift is read as one image
//! ([`ComposedBodyDemand`]), because the shift is applied where its parts are
//! composited (`impostor_unpremultiply.wgsl`): so the shift reaches it whether
//! it would have been drawn part by part or as one card.
//!
//! A portrait of the look takes the same shift (`shifted_image`).
//!
//! ⚠ A body drawn from its baked sheet keeps its own colours (see
//! `CharacterColorShift`).

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_characters::actor::{CharacterForm, WornSkin};
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_sim_view::ActorRenderIndex;
use ambition_sprite_sheet::character::rigged::ComposedBodyDemand;
use ambition_sprite_sheet::character::CharacterColorShift;
use bevy::prelude::*;

use super::actors::rigged::RiggedPresentedBy;
use super::primitives::FeatureVisual;

/// Marks a [`CharacterColorShift`] this module put on, so only those are
/// taken off when the look changes (a shift another system set stands).
#[derive(Component)]
pub struct AuthoredColorShift;

/// The shader function that turns a colour (`ambition_render::color_shift`), for
/// the shaders that import it.
pub(crate) fn install_shader(app: &mut App) {
    if app.world().contains_resource::<Assets<bevy::shader::Shader>>() {
        bevy::shader::load_shader_library!(app, "color_shift.wgsl");
    }
}

/// The shift the catalog row of `look` names, if any.
pub fn authored_shift(catalog: &CharacterCatalog, look: &str) -> Option<CharacterColorShift> {
    catalog.get(look)?.color_shift.map(|spec| CharacterColorShift {
        hue_degrees: spec.hue_degrees,
        saturation: spec.saturation,
        value: spec.value,
    })
}

/// Each drawn body wears its look's authored shift.
///
/// A player's body is drawn on its own entity, which holds its look. An actor
/// is drawn on a [`FeatureVisual`], and [`ActorRenderIndex`] holds its look.
pub fn wear_authored_color_shifts(
    mut commands: Commands,
    catalog: Res<CharacterCatalog>,
    bodies: Query<
        (Entity, Option<&WornSkin>, Option<&CharacterForm>, Option<&CharacterColorShift>, Has<AuthoredColorShift>),
        Or<(With<WornSkin>, With<CharacterForm>)>,
    >,
    actors: Option<Res<ActorRenderIndex>>,
    rooms: LiveRooms,
    visuals: Query<
        (Entity, &FeatureVisual, Option<&CharacterColorShift>, Has<AuthoredColorShift>),
        (Without<WornSkin>, Without<CharacterForm>),
    >,
) {
    let own = bodies.iter().map(|(body, skin, form, worn, authored)| {
        (body, skin.map(WornSkin::id).or_else(|| form.map(CharacterForm::id)), worn, authored)
    });
    let drawn_for = visuals.iter().map(|(body, visual, worn, authored)| {
        let actor = actors.as_ref().and_then(|index| index.get_in(&visual.id, rooms.of(body)));
        (body, actor.and_then(|actor| actor.sprite_character_id.as_deref()), worn, authored)
    });
    for (body, look, worn, authored) in own.chain(drawn_for) {
        match (look.and_then(|look| authored_shift(&catalog, look)), worn) {
            (Some(shift), current) if current != Some(&shift) && (current.is_none() || authored) => {
                commands.entity(body).try_insert((shift, AuthoredColorShift));
            }
            (None, Some(_)) if authored => {
                commands.entity(body).try_remove::<(CharacterColorShift, AuthoredColorShift)>();
            }
            _ => {}
        }
    }
}

/// A part-drawn body with a shift is read as one image this frame.
pub fn declare_color_shift_demand(
    bodies: Query<(Entity, &CharacterColorShift), With<RiggedPresentedBy>>,
    mut demand: ResMut<ComposedBodyDemand>,
) {
    for (body, shift) in &bodies {
        if *shift != CharacterColorShift::NONE {
            demand.declare(body);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> CharacterCatalog {
        let row = |name: &str, extra: &str| {
            format!(
                r#""{name}": (
                    display_name: "{name}",
                    manifest: "sprites/scout.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                    {extra}
                ),"#
            )
        };
        let data = ambition_characters::actor::character_catalog::try_parse_catalog(&format!(
            r#"(
                brain_presets: {{ "idle": StandStill }},
                action_set_presets: {{ "peaceful": (move_style: Walk) }},
                characters: {{ {} {} }},
            )"#,
            row("scout", ""),
            row("scout_ember", r#"form_of: Some("scout"), color_shift: Some((hue_degrees: 120.0)),"#),
        ))
        .expect("the fixture catalog parses");
        CharacterCatalog::from_data(data)
    }

    /// A body wearing a look whose row names a shift carries it; back in its
    /// own look it is drawn as authored; a shift another system set stands.
    #[test]
    fn a_body_wears_its_looks_colour_shift() {
        let mut app = App::new();
        app.insert_resource(catalog()).add_systems(Update, wear_authored_color_shifts);
        let body = app.world_mut().spawn(CharacterForm::new("scout")).id();
        app.update();
        assert!(app.world().get::<CharacterColorShift>(body).is_none(), "its own look has no shift");

        app.world_mut().entity_mut(body).insert(CharacterForm::new("scout_ember"));
        app.update();
        assert_eq!(app.world().get::<CharacterColorShift>(body), Some(&CharacterColorShift::hue(120.0)));

        app.world_mut().entity_mut(body).insert(CharacterForm::new("scout"));
        app.update();
        assert!(app.world().get::<CharacterColorShift>(body).is_none(), "the look's shift comes off with it");

        let tinted = app.world_mut().spawn((CharacterForm::new("scout"), CharacterColorShift::hue(30.0))).id();
        app.update();
        assert_eq!(app.world().get::<CharacterColorShift>(tinted), Some(&CharacterColorShift::hue(30.0)), "a shift set elsewhere stands");
    }
}
