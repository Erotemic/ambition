//! Project route declarations into active camera, defense and HUD presentation.

use ambition_platformer2d_shared_tangle::gameplay_presentation::{
    ActiveDefensePresentationPolicy, ActiveGameplayPresentationProfiles, ActiveHudDeclaration,
    ActivePlayerGlow, DefensePresentationCatalog, DefensePresentationPolicy,
    GameplayPresentationProfileCatalog, HudDeclaration, HudDeclarationCatalog, PlayerGlowCatalog,
};
use bevy::prelude::*;

/// Copy the active route's declared profiles into the resource the host
/// consumes.
///
/// This is the ONLY place routes and presentation meet. It lives in the
/// provider crate because that is the layer that already knows about the shell
/// router; `ambition_platformer2d_host` deliberately cannot see routes at all, and so cannot
/// grow a game-name branch even by accident.
///
/// A route with no declaration — the launcher, a menu, a provider that opted
/// out — resolves to the engine default, which is today's full-bleed normal
/// framing. That is what keeps full-screen menus and startup presentation
/// usable across the whole display.
pub fn select_active_presentation_profiles(
    router: Res<ambition_game_shell::ShellRouter>,
    catalog: Option<Res<GameplayPresentationProfileCatalog>>,
    mut active: ResMut<ActiveGameplayPresentationProfiles>,
) {
    let declared = router
        .active
        .as_ref()
        .zip(catalog.as_deref())
        .and_then(|(active, catalog)| catalog.get(active.route_id.as_str()))
        .copied()
        .unwrap_or_default();
    if active.0 != declared {
        active.0 = declared;
    }
}

/// Copy the active route's defense presentation declaration into the resource
/// the renderer consumes.
///
/// The provider owns the route lookup; the renderer sees only the selected
/// policy and therefore cannot grow game-name branches. A route that declares
/// nothing gets no shared defense effect — games opt into those cues explicitly.
pub fn select_active_defense_presentation(
    router: Res<ambition_game_shell::ShellRouter>,
    catalog: Option<Res<DefensePresentationCatalog>>,
    mut active: ResMut<ActiveDefensePresentationPolicy>,
) {
    let declared = router
        .active
        .as_ref()
        .zip(catalog.as_deref())
        .and_then(|(active, catalog)| catalog.get(active.route_id.as_str()))
        .copied()
        .unwrap_or_else(DefensePresentationPolicy::none);
    if active.0 != declared {
        active.0 = declared;
    }
}

/// Copy the active route's player glow into the resource the renderer
/// consumes. Parallel to [`select_active_defense_presentation`]: a route that
/// declares no glow gets none, so one game's glow does not stay on in the next.
pub fn select_active_player_glow(
    router: Res<ambition_game_shell::ShellRouter>,
    catalog: Option<Res<PlayerGlowCatalog>>,
    mut active: ResMut<ActivePlayerGlow>,
) {
    let declared = router
        .active
        .as_ref()
        .zip(catalog.as_deref())
        .and_then(|(active, catalog)| catalog.get(active.route_id.as_str()))
        .copied();
    if active.0 != declared {
        active.0 = declared;
    }
}

/// Copy the active route's declared HUD into the resource the renderer
/// consumes.
///
/// Exactly parallel to [`select_active_presentation_profiles`], and here for
/// the same reason: this is the only place routes and HUD declarations meet,
/// and `ambition_render` cannot see routes at all, so it cannot grow a
/// game-name branch even by accident.
///
/// A route with no declaration — the launcher, a menu, a game that wants no
/// HUD — resolves to `None`, and the renderer draws no HUD surface.
pub fn select_active_hud_declaration(
    router: Res<ambition_game_shell::ShellRouter>,
    catalog: Option<Res<HudDeclarationCatalog>>,
    mut active: ResMut<ActiveHudDeclaration>,
) {
    let declared = router
        .active
        .as_ref()
        .zip(catalog.as_deref())
        .and_then(|(active, catalog)| catalog.get(active.route_id.as_str()))
        .cloned();
    update_active_hud_declaration(&mut active, declared);
}

fn update_active_hud_declaration(
    active: &mut ActiveHudDeclaration,
    declared: Option<HudDeclaration>,
) -> bool {
    // Equal slot COUNTS do not imply equal declarations. Two routes can each
    // have one slot while disagreeing on id, style, region, or centering; the
    // old length-only check left the previous route's HUD active indefinitely.
    if active.0 == declared {
        return false;
    }
    active.0 = declared;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::HudSlotSpec;

    #[test]
    fn defense_presentation_follows_the_active_route_in_a_multi_game_host() {
        use ambition_game_shell::{
            ActiveShellExperience, ShellActivationId, ShellExperienceId, ShellRouteId, ShellRouter,
        };

        use ambition_platformer2d_shared_tangle::gameplay_presentation::DefenseCueCauses;

        let shared = DefensePresentationPolicy::shared_iframe_blink();
        let empowerment_blinks = shared.with_blink(DefenseCueCauses::EMPOWERED);

        let mut catalog = DefensePresentationCatalog::default();
        catalog.insert("shared", shared);
        catalog.insert("empowerment-blinks", empowerment_blinks);

        let active = |route: &str| ActiveShellExperience {
            activation_id: ShellActivationId(1),
            route_id: ShellRouteId::new(route),
            experience_id: ShellExperienceId::new(route),
            parameters: Default::default(),
            load_authorization: None,
            prepared_session: None,
        };

        let mut app = bevy::app::App::new();
        // ⛔ NOT `ShellRouter { active, ..Default::default() }`. Functional
        // update needs every field VISIBLE even where it names none of them,
        // and the router keeps its activation counters private — so that form
        // stopped compiling the day they became private, taking the whole
        // `--workspace --lib` gate with it.
        let mut router = ShellRouter::default();
        router.active = Some(active("shared"));
        app.insert_resource(router)
            .insert_resource(catalog)
            .init_resource::<ActiveDefensePresentationPolicy>()
            .add_systems(bevy::app::Update, select_active_defense_presentation);

        app.update();
        assert_eq!(
            app.world().resource::<ActiveDefensePresentationPolicy>().0,
            shared
        );

        app.world_mut().resource_mut::<ShellRouter>().active = Some(active("empowerment-blinks"));
        app.update();
        assert_eq!(
            app.world().resource::<ActiveDefensePresentationPolicy>().0,
            empowerment_blinks,
            "the previous game's shared-effect policy leaked across the route switch"
        );

        app.world_mut().resource_mut::<ShellRouter>().active = Some(active("undeclared"));
        app.update();
        assert_eq!(
            app.world().resource::<ActiveDefensePresentationPolicy>().0,
            DefensePresentationPolicy::none(),
            "an undeclared route inherited the last gameplay route's defense effects"
        );
    }

    #[test]
    fn equal_sized_route_huds_still_replace_each_other() {
        let old = HudDeclaration::new().slot(HudSlotSpec::new("rings"));
        let next =
            HudDeclaration::new().slot(HudSlotSpec::new("score").centered().with_font_size(30.0));
        let mut active = ActiveHudDeclaration(Some(old));

        assert!(update_active_hud_declaration(
            &mut active,
            Some(next.clone()),
        ));
        assert_eq!(active.0, Some(next));
    }

    #[test]
    fn identical_route_hud_is_left_unchanged() {
        let declaration = HudDeclaration::new().slot(HudSlotSpec::new("rings"));
        let mut active = ActiveHudDeclaration(Some(declaration.clone()));
        assert!(!update_active_hud_declaration(
            &mut active,
            Some(declaration.clone()),
        ));
        assert_eq!(active.0, Some(declaration));
    }
}
