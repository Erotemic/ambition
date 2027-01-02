#[test]
fn the_host_omits_only_what_the_game_does_not_use() {
    ambition_platformer2d::assert_host_omits_only_unused(
        ambition_demo_sanic_app::build_demo_app(),
        ambition_demo_sanic_app::ENGINE_PROFILE,
        ambition_demo_sanic::SANIC_MODE,
    );
}
