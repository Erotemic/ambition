//! Unit tests for the New Game's fresh-run reducers. The room rebuild, the
//! body placement and the domain restores are the checkpoint restore's, and
//! `session::checkpoint`'s tests cover them.

use super::*;

/// The run's save and registries are wiped only inside a fresh-run commit. The
/// first run, without the marker, is a death's restore and is the control.
#[test]
fn a_fresh_run_wipes_the_save_and_the_quest_registry() {
    let mut app = App::new();
    app.init_resource::<AmbitionGameSave>();
    app.init_resource::<QuestRegistry>();
    app.init_resource::<ambition_combat::events::GameplayBanner>();
    app.add_systems(Update, begin_fresh_run);
    {
        let mut save = app.world_mut().resource_mut::<AmbitionGameSave>();
        save.data_mut().set_flag("npc_kira_hostile", true);
        save.data_mut().set_encounter(
            "goblin_encounter",
            ambition_persistence::save_data::PersistedEncounterState::Cleared,
        );
    }
    app.world_mut().resource_mut::<QuestRegistry>().initialized = true;

    for fresh in [false, true] {
        if fresh {
            app.insert_resource(FreshRunRestore);
        }
        app.update();
        let save = app.world().resource::<AmbitionGameSave>().data();
        assert_eq!(save.flag("npc_kira_hostile"), !fresh, "fresh = {fresh}");
        assert_eq!(
            save.encounter("goblin_encounter")
                == ambition_persistence::save_data::PersistedEncounterState::Untouched,
            fresh,
        );
        assert_eq!(app.world().resource::<QuestRegistry>().initialized, !fresh);
        assert_eq!(
            app.world().resource::<ambition_combat::events::GameplayBanner>().text == "SANDBOX RESET",
            fresh,
        );
    }
}

/// The transient clear runs only inside a fresh-run commit. The same schedule
/// run without the marker is a death's restore, and it clears nothing.
#[test]
fn a_fresh_run_dismisses_the_summoned_companions() {
    let mut app = App::new();
    app.add_systems(
        Update,
        dismiss_summoned_companions_on_fresh_run.run_if(resource_exists::<FreshRunRestore>),
    );
    let ally = app.world_mut().spawn(ambition_combat::components::SummonedCompanion).id();

    // A death's restore is the control: the companion stays.
    app.update();
    assert!(app.world().get_entity(ally).is_ok());

    app.insert_resource(FreshRunRestore);
    app.update();
    assert!(app.world().get_entity(ally).is_err(), "the summoned ally is dismissed");
}
