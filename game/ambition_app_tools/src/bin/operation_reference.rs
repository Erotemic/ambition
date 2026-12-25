//! Write the authored-operation reference ([`ambition_app::operation_reference`])
//! for the assembled game:
//!
//! ```text
//! cargo run -p ambition_app_tools --features game --bin operation_reference -- docs/sdk
//! ```
//!
//! writes `authored-operations.md` (for a reader) and `authored-operations.json`
//! (for `scripts/lib/task_packet.py`) into the directory given. Run it from the
//! workspace root: the digests of the publishing files are read from there.

use ambition_app::rl_sim::{Platformer2dSimHarnessOptions, TimestepMode};

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "docs/sdk".into()));
    let options = Platformer2dSimHarnessOptions::default().with_timestep(TimestepMode::fixed_60hz());
    let sim = ambition_app::app::project::sim_for(None, options).expect("the sandbox builds");
    let reference = ambition_app::operation_reference::render(sim.world(), |path| std::fs::read(path).ok());
    std::fs::write(out.join("authored-operations.md"), &reference.markdown).expect("the reference page is written");
    std::fs::write(out.join("authored-operations.json"), reference.json_text()).expect("the reference data is written");
}
