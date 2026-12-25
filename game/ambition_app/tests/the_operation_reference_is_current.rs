#![cfg(feature = "rl_sim")]
//! The authored-operation reference (`docs/sdk/authored-operations.{md,json}`)
//! says what the assembled game's catalogs publish now.
//!
//! It is generated from the catalogs, and this regenerates it and compares:
//! a command or condition added, removed or renamed, a parameter, summary,
//! result or cancellation changed, all fail here until the reference is
//! made again (`AMBITION_BLESS=1` writes it, as the generator does). The
//! digests of the publishing files are not compared: they are what a reader
//! uses between regenerations to see which files changed since
//! (`scripts/lib/task_packet.py`), and an edit that changes no operation does
//! not make the reference wrong.

use ambition_app::rl_sim::{Platformer2dSimHarnessOptions, TimestepMode};

#[test]
fn the_operation_reference_is_current() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let options = Platformer2dSimHarnessOptions::default().with_timestep(TimestepMode::fixed_60hz());
    let sim = ambition_app::app::project::sim_for(None, options).expect("the sandbox builds");
    let reference = ambition_app::operation_reference::render(sim.world(), |path| std::fs::read(root.join(path)).ok());
    let (md_path, json_path) =
        (root.join("docs/sdk/authored-operations.md"), root.join("docs/sdk/authored-operations.json"));
    if std::env::var_os("AMBITION_BLESS").is_some() {
        std::fs::write(&md_path, &reference.markdown).expect("the reference page is written");
        std::fs::write(&json_path, reference.json_text()).expect("the reference data is written");
        return;
    }
    let committed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).expect("the reference data is committed"))
            .expect("the reference data reads");
    let regenerate = ambition_app::operation_reference::REGENERATE;
    let operations = |json: &serde_json::Value| json["operations"].as_array().cloned().unwrap_or_default();
    let (now, then) = (operations(&reference.json), operations(&committed));
    let id = |row: &serde_json::Value| format!("{} {}", row["kind"].as_str().unwrap_or("?"), row["id"].as_str().unwrap_or("?"));
    let differ: Vec<String> = now
        .iter()
        .filter(|row| !then.contains(row))
        .map(|row| format!("published differently or new: {}", id(row)))
        .chain(then.iter().filter(|row| !now.iter().any(|current| id(current) == id(row))).map(|row| format!("removed: {}", id(row))))
        .collect();
    assert!(differ.is_empty(), "the operation reference is stale ({differ:?}); run `{regenerate}` or AMBITION_BLESS=1");
    assert_eq!(
        std::fs::read_to_string(&md_path).expect("the reference page is committed"),
        reference.markdown,
        "the reference page is stale; run `{regenerate}` or AMBITION_BLESS=1"
    );
}
