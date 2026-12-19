use super::*;

#[test]
fn capture_preserves_camera_ownership_on_a_route() {
    use bevy::ecs::system::RunSystemOnce;

    let mut world = World::new();
    let mut images = Assets::<Image>::default();
    let capture = images.add(Image::default());
    let private = images.add(Image::default());
    world.insert_resource(SceneCaptureTarget { image: capture.clone() });
    world.init_resource::<SceneCaptureRuntime>();
    let plane = world.spawn((Camera2d, Camera {
        is_active: false,
        clear_color: ClearColorConfig::None,
        ..default()
    })).id();
    let atlas = world.spawn((Camera2d, RenderTarget::Image(private.clone().into()))).id();
    let card = world.spawn((Camera3d::default(), CardViewCamera)).id();

    world.run_system_once(adopt_route_cameras).unwrap();
    let plane_camera = world.get::<Camera>(plane).unwrap();
    assert!(!plane_camera.is_active);
    assert!(matches!(plane_camera.clear_color, ClearColorConfig::None));
    assert_eq!(world.get::<RenderTarget>(plane).unwrap().as_image(), Some(&capture));
    assert_eq!(world.get::<RenderTarget>(atlas).unwrap().as_image(), Some(&private));
    assert!(matches!(world.get::<RenderTarget>(card), Some(RenderTarget::Window(_))));
}

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_string).collect()
}

fn room_args(extra: &str) -> Vec<String> {
    args(&format!("blink_run 0,0 /tmp/t.png {extra}"))
}

#[test]
fn the_flag_names_a_frame_of_the_press_and_both_spellings_agree() {
    let spaced = SceneCaptureConfig::from_args(room_args("--press Enter --press-during 3"))
        .expect("spaced form parses");
    let joined = SceneCaptureConfig::from_args(room_args("--press=Enter --press-during=3"))
        .expect("joined form parses");
    assert_eq!(spaced.press_during, Some(3));
    assert_eq!(joined.press_during, Some(3));
}

#[test]
fn a_capture_that_did_not_ask_for_the_flag_does_not_get_it() {
    // `press_during_shutter_frame` returning `None` keeps every existing
    // capture unchanged, so assert it directly.
    let config = SceneCaptureConfig::from_args(room_args("--press Down,Enter"))
        .expect("a plain press capture parses");
    assert_eq!(config.press_during, None);
    for shot in 0..4 {
        for stride in 1..4 {
            assert_eq!(
                press_during_shutter_frame(config.press_during, shot, stride),
                None,
                "a capture without --press-during must never open the shutter mid-sequence"
            );
        }
    }
}

#[test]
fn the_shutter_opens_the_frame_after_the_one_the_caller_named() {
    // `--press-during 1`: one press frame has happened, so the shot is on
    // the next one, where a tap's key is still held.
    let config = SceneCaptureConfig::from_args(room_args("--press Enter --press-during 1"))
        .expect("parses");
    let mut runtime = SceneCaptureRuntime::default();
    runtime.press_frames = 1;
    assert!(
        !press_during_shutter_is_open(&config, &runtime),
        "the frame the step was delivered on has not been rendered with it yet"
    );
    runtime.press_frames = 2;
    assert!(press_during_shutter_is_open(&config, &runtime));
}

#[test]
fn a_sequence_spaces_its_shots_by_the_stride_in_press_frames() {
    // The ordinary `stride_left` countdown returns before the press
    // driver, so these are counted in press-driving frames.
    let config = SceneCaptureConfig::from_args(room_args(
        "--press hold:up --press-during 2 --frames 3 --stride 5",
    ))
    .expect("parses");
    let at = |shot| press_during_shutter_frame(config.press_during, shot, config.stride);
    assert_eq!(at(0), Some(2));
    assert_eq!(at(1), Some(7));
    assert_eq!(at(2), Some(12));
}

#[test]
fn a_frame_count_the_press_cannot_reach_is_refused_not_rounded() {
    // A sequence too short to contain the named frame must not return the
    // ordinary post-press capture.
    let config = SceneCaptureConfig::from_args(room_args("--press Enter --press-during 9"))
        .expect("parses");
    let mut runtime = SceneCaptureRuntime::default();
    // Enter is two frames: press and release. "Spent" is the cursor, not
    // the frame count.
    runtime.press_frames = 2;
    runtime.press_cursor = config.press.len();
    assert!(!press_during_shutter_is_open(&config, &runtime));
    complete_press_sequence_if_spent(&config, &mut runtime);
    assert!(
        runtime.press_during_missed,
        "a spent sequence must report the frame it never reached"
    );
    assert!(
        runtime.press_done_frame.is_none(),
        "and must NOT fall through into the ordinary post-press shutter"
    );
}

#[test]
fn a_press_that_reaches_the_frame_never_reports_a_miss() {
    // The other path: a sequence still running when the shutter opens
    // reports nothing, so the guard above is not trivially always firing.
    let config =
        SceneCaptureConfig::from_args(room_args("--press hold:up,wait:30 --press-during 2"))
            .expect("parses");
    let mut runtime = SceneCaptureRuntime::default();
    runtime.press_cursor = 1;
    runtime.press_wait = 20;
    complete_press_sequence_if_spent(&config, &mut runtime);
    assert!(!runtime.press_during_missed);
}

#[test]
fn the_flag_is_refused_where_it_would_read_as_honoured_and_do_nothing() {
    let no_press = SceneCaptureConfig::from_args(room_args("--press-during 2"))
        .expect_err("--press-during without --press is refused");
    assert!(no_press.contains("no --press was given"), "{no_press}");

    let zero = SceneCaptureConfig::from_args(room_args("--press Enter --press-during 0"))
        .expect_err("frame 0 is refused");
    assert!(zero.contains("first frame of the input is 1"), "{zero}");

    let words = SceneCaptureConfig::from_args(room_args("--press Enter --press-during soon"))
        .expect_err("a non-integer is refused");
    assert!(words.contains("wants a frame count"), "{words}");
}
