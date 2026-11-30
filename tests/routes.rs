//! The routes in `scripts/routes/`, each a replay that reaches a goal of
//! `Game::goals`, replayed under the per-step checks. `route_won.json` goes from
//! the title to the win against a red side that stands still: recruit riflemen
//! and wait while they train, send every squad round the south to the east
//! wall of red's fort, out of reach of red's squads at its gate, and besiege it.

use engine::prelude::*;
use rts::World;

#[test]
fn every_route_reaches_its_goal() {
    let count = check_routes::<World>("scripts/routes").unwrap_or_else(|failures| panic!("{failures}"));
    assert!(count >= 1, "no routes in scripts/routes");
}
