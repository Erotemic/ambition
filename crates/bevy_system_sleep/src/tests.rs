use bevy_app::{AppLabel, PostUpdate, PreUpdate, SubApp, Update};

use super::*;

#[derive(Component)]
struct Effect;

#[derive(Resource, Default)]
struct Ran(Vec<&'static str>);

#[derive(AppLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Other;

fn run(name: &'static str) -> impl FnMut(ResMut<Ran>) {
    move |mut ran| ran.0.push(name)
}

fn an_app() -> App {
    let mut app = App::new();
    app.init_resource::<Ran>().add_systems(Update, run("host"));
    let in_use = |world: &World| world.try_query::<&Effect>().is_some_and(|mut effects| effects.iter(world).next().is_some());
    sleep_until(&mut app, &[], in_use, |app| {
        app.add_systems(PreUpdate, run("pre")).add_systems(Update, run("feature")).add_systems(PostUpdate, run("draw"));
    });
    app.add_systems(Update, run("later"));
    app
}

fn frame(app: &mut App) -> Vec<&'static str> {
    app.update();
    let mut ran = std::mem::take(&mut app.world_mut().resource_mut::<Ran>().0);
    ran.sort_unstable();
    ran
}

fn settle(app: &mut App) {
    for _ in 0..LINGER {
        frame(app);
    }
}

#[test]
fn only_the_systems_of_the_feature_sleep() {
    let mut app = an_app();
    assert_eq!(frame(&mut app), ["draw", "feature", "host", "later", "pre"], "it lingers at the start");
    settle(&mut app);
    assert_eq!(frame(&mut app), ["host", "later"]);
    app.world_mut().spawn(Effect);
    assert_eq!(frame(&mut app), ["draw", "feature", "host", "later", "pre"]);
}

#[test]
fn what_update_makes_is_drawn_in_the_same_frame() {
    let mut app = an_app();
    app.add_systems(Update, |mut commands: Commands, mut frames: Local<u32>| {
        *frames += 1;
        if *frames == 20 {
            commands.spawn(Effect);
        }
    });
    for _ in 0..19 {
        frame(&mut app);
    }
    assert_eq!(frame(&mut app), ["draw", "host", "later"]);
}

#[test]
fn a_feature_sees_its_last_removal() {
    #[derive(Resource, Default)]
    struct Removed(usize);
    let mut app = App::new();
    app.init_resource::<Removed>();
    let in_use = |world: &World| world.try_query::<&Effect>().is_some_and(|mut effects| effects.iter(world).next().is_some());
    sleep_until(&mut app, &[], in_use, |app| {
        app.add_systems(Update, |mut gone: RemovedComponents<Effect>, mut removed: ResMut<Removed>| removed.0 += gone.read().count());
    });
    let effect = app.world_mut().spawn(Effect).id();
    for _ in 0..20 {
        app.update();
    }
    app.world_mut().despawn(effect);
    app.update();
    assert_eq!(app.world().resource::<Removed>().0, 1);
}

#[test]
fn an_asleep_system_does_not_ask_its_other_conditions() {
    let mut app = App::new();
    app.init_resource::<Ran>().insert_resource(Allowed(false));
    #[derive(Resource)]
    struct Allowed(bool);
    #[derive(Resource)]
    struct Used;
    static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    fn allowed(allowed: Res<Allowed>) -> bool {
        ASKED.fetch_add(1, Ordering::Relaxed);
        allowed.0
    }
    sleep_until(&mut app, &[], |world| world.contains_resource::<Used>(), |app| {
        app.add_systems(Update, run("feature").run_if(allowed));
    });
    settle(&mut app);
    let asked = ASKED.load(Ordering::Relaxed);
    assert_eq!(frame(&mut app), [""; 0]);
    assert_eq!(ASKED.load(Ordering::Relaxed), asked);
    app.insert_resource(Used);
    assert_eq!(frame(&mut app), [""; 0], "its own condition still holds it");
    assert_eq!(ASKED.load(Ordering::Relaxed), asked + 1);
    app.insert_resource(Allowed(true));
    assert_eq!(frame(&mut app), ["feature"]);
}

#[test]
fn the_systems_of_a_sub_app_sleep_too_and_those_a_plugin_adds_when_it_finishes() {
    #[derive(Resource)]
    struct Used;
    struct Late(&'static str);
    impl Plugin for Late {
        fn build(&self, _: &mut App) {}
        fn is_unique(&self) -> bool {
            false
        }
        fn finish(&self, app: &mut App) {
            app.sub_app_mut(Other).add_systems(Update, run(self.0));
        }
    }
    let mut app = App::new();
    let mut sub = SubApp::new();
    sub.update_schedule = Some(Update.intern());
    sub.init_resource::<Ran>();
    app.insert_sub_app(Other, sub);
    app.add_plugins(Late("host before"));
    sleep_until(&mut app, &[Other.intern()], |world| world.contains_resource::<Used>(), |app| {
        app.sub_app_mut(Other).add_systems(Update, run("sub"));
        app.add_plugins(Late("sub late"));
    });
    app.add_plugins(Late("host"));
    app.finish();
    app.cleanup();
    let ran = |app: &mut App| {
        app.update();
        let mut ran = std::mem::take(&mut app.sub_app_mut(Other).world_mut().resource_mut::<Ran>().0);
        ran.sort_unstable();
        ran
    };
    assert_eq!(ran(&mut app), ["host", "host before", "sub", "sub late"]);
    for _ in 0..LINGER {
        ran(&mut app);
    }
    assert_eq!(ran(&mut app), ["host", "host before"]);
    app.insert_resource(Used);
    assert_eq!(ran(&mut app), ["host", "host before", "sub", "sub late"]);
}
