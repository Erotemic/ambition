//! The perspiration check on the avenue of Springtime (`cutscenes/springtime.ron`):
//! a man who ran for bread is taken, a captain who is wetter is thanked, and
//! the loaf stays.

use ambition_app::AgentAction;

use crate::common::{base, scenario::Scenario};

#[test]
#[ignore = "dev check: change the check at Springtime or its people"]
fn the_check_takes_the_man_and_leaves_the_loaf() {
    let mut street = Scenario::in_room("evil_springtime_avenue");
    assert!(street.holds("actor.count_is npc_springtime_trott 1"));
    street.sim.teleport_player((3290.0, 980.0));
    for frame in 0..60 * 90 {
        if street.holds("world.flag_set springtime_check_seen") {
            break;
        }
        street.sim.step(AgentAction { confirm: frame % 10 == 0, ..base() });
    }
    assert!(street.holds("world.flag_set springtime_check_seen"), "the scene did not end");
    assert!(street.holds("world.flag_set springtime_trott_taken"));
    street.until("actor.count_is npc_springtime_trott 0", 40.0).unwrap();
    street.until("actor.count_is npc_springtime_brow 0", 40.0).unwrap();
    assert!(street.holds("actor.count_is npc_springtime_kerchief 1"), "she keeps her post");
}
