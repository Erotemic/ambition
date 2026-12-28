//! The acceptance criterion for the whole content-compiler program:
//!
//! > valid character addition → validates without rebuilding Rust
//!
//! These tests spawn the already-built binary and edit content in a temporary
//! directory the binary has never seen. Successful validation therefore proves
//! that content changes do not require rebuilding Rust.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The binary as cargo built it. Spawning this — rather than calling the
/// library — is the whole point: it is the artifact an author actually runs.
const CLI: &str = env!("CARGO_BIN_EXE_ambition_content");

/// Ambition's shipped data directory.
fn shipped_data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../game/ambition_content/assets/data")
}

/// The file that holds the character these tests edit.
const NEWCOMER: &str = "data/characters/npc_test_newcomer.ron";

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    /// A pack holding a COPY of the shipped cast: its shared presets and each
    /// character's file. Real content, so the timing below is the timing an
    /// author sees.
    fn with_shipped_catalog(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ambition_fast_validation/{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data/characters")).expect("temp pack");
        std::fs::copy(shipped_data().join("character_catalog.ron"), root.join("data/character_catalog.ron"))
            .expect("the shipped presets are readable");
        // What the cast names: its items, and the looks of its shots.
        for file in ["held_items.ron", "projectile_visuals.ron"] {
            std::fs::copy(shipped_data().join(file), root.join("data").join(file)).expect("a shipped file is readable");
        }
        for file in std::fs::read_dir(shipped_data().join("characters")).expect("the shipped characters are readable") {
            let file = file.expect("a character file");
            std::fs::copy(file.path(), root.join("data/characters").join(file.file_name())).expect("copy a character");
        }
        let sandbox = Self { root };
        sandbox.write_manifest();
        sandbox
    }

    /// Declare every file of the cast that is there now.
    fn write_manifest(&self) {
        let mut names: Vec<String> = std::fs::read_dir(self.root.join("data/characters"))
            .expect("read characters")
            .map(|file| file.expect("a character file").file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let rows: String = names
            .iter()
            .map(|name| format!("(path: \"data/characters/{name}\", schema: \"character_catalog\", version: 2),\n"))
            .collect();
        std::fs::write(
            self.root.join("pack.ron"),
            format!(
                r#"(
                id: "ambition",
                version: "0.1.0",
                namespace: "ambition",
                requires: [],
                sources: [
                    (path: "data/character_catalog.ron", schema: "character_catalog", version: 2),
                    (path: "data/held_items.ron", schema: "held_items", version: 1),
                    (path: "data/projectile_visuals.ron", schema: "projectile_visuals", version: 1),
                    {rows}
                ],
            )"#
            ),
        )
        .expect("write manifest");
    }

    fn write_newcomer(&self, text: &str) {
        std::fs::write(self.root.join(NEWCOMER), text).expect("write the newcomer");
        self.write_manifest();
    }

    /// Run the built binary. Returns (exit code, stdout+stderr, elapsed).
    fn validate(&self, extra: &[&str]) -> (i32, String, Duration) {
        let started = Instant::now();
        let output = Command::new(CLI)
            .arg(&self.root)
            // Assets are not what these tests are about, and the sandbox has
            // none: this keeps the measurement about SCHEMA + REFERENCES.
            .arg("--no-asset-check")
            .args(extra)
            .output()
            .expect("the CLI is built and runnable");
        let elapsed = started.elapsed();
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        (output.status.code().unwrap_or(-1), text, elapsed)
    }
}

#[test]
fn validating_a_character_edit_does_not_rebuild_rust() {
    let sandbox = Sandbox::with_shipped_catalog("edit_cycle");

    // 1. The shipped catalog, as authored.
    let (code, first, baseline) = sandbox.validate(&[]);
    assert_eq!(code, 0, "the shipped catalog validates:\n{first}");
    assert!(
        first.contains("× character"),
        "it reports the cast:\n{first}"
    );

    // 2. ADD a character — the exact act the acceptance criterion names. No
    //    cargo runs between here and step 3.
    let added = r#"(
    characters: {
        "npc_test_newcomer": (
            display_name: "Test Newcomer",
            manifest: "sprites/goblin_spritesheet.ron",
            tier: MainHall,
            body_kind: Standard,
            composition: None,
            default_brain: "stand_still",
            default_action_set: "peaceful",
            tags: [],
        ),
    },
)"#;
    sandbox.write_newcomer(added);

    let (code, second, after_add) = sandbox.validate(&[]);
    assert_eq!(
        code, 0,
        "a valid character addition validates — WITHOUT a rebuild:\n{second}"
    );
    assert!(
        second.contains("Test Newcomer") || !second.contains("error"),
        "no errors after a valid addition:\n{second}"
    );

    // 3. And it is a DIFFERENT answer, not a cached one. If the binary had
    //    embedded the catalog it would report the old fingerprint forever,
    //    which is precisely the coupling this whole program removes.
    let fingerprint_of = |text: &str| {
        text.lines()
            .next()
            .and_then(|line| line.split("fingerprint ").nth(1))
            .map(str::trim)
            .unwrap_or("<none>")
            .to_string()
    };
    assert_ne!(
        fingerprint_of(&first),
        fingerprint_of(&second),
        "adding a character moved the pack fingerprint — the binary is reading the file, not a \
         copy compiled into itself"
    );

    // 4. A BROKEN edit is caught, in the same cycle, at the same cost.
    sandbox.write_newcomer(&added.replacen(
        r#"default_brain: "stand_still","#,
        r#"default_brain: "stand_stil","#,
        1,
    ));
    let (code, third, after_break) = sandbox.validate(&[]);
    assert_eq!(code, 1, "a typo is refused:\n{third}");
    assert!(
        third.contains("unknown-preset") && third.contains("npc_test_newcomer"),
        "and the refusal names the preset AND the character that named it:\n{third}"
    );
    assert!(
        third.contains("did you mean `stand_still`?"),
        "and answers the typo rather than only rejecting it:\n{third}"
    );

    // The measurement the program asked us to track. Not a threshold assertion
    // — a number in the log, because the claim is "milliseconds, not minutes"
    // and an author reading this test should see the actual figure.
    println!(
        "validation latency (real shipped cast):\n  \
         baseline {:?}\n  after adding a character {:?}\n  after breaking it {:?}",
        baseline,
        after_add,
        after_break
    );
    // One order-of-magnitude sanity bound. A ~10 minute rebuild is 600_000 ms;
    // this asserts three orders of magnitude better than that, which no cargo
    // invocation could ever satisfy.
    assert!(
        after_add < Duration::from_secs(2),
        "validation took {after_add:?} — the point of this path is that it is not a build"
    );
}

// `the_shipped_pack_has_no_schema_reference_or_conflict_errors` is in
// `game/ambition_content_schemas/tests/`: Ambition's pack names Ambition's own
// schemas, so its check binary (`ambition_content_check`) reads it.

#[test]
fn the_strict_asset_path_still_refuses_on_real_content() {
    // Copy the shipped catalog into a pack with no assets so strict validation
    // has genuinely unresolved references independent of the shipped pack's
    // current completeness.
    let sandbox = Sandbox::with_shipped_catalog("strict_assets");
    let output = Command::new(CLI)
        .arg(&sandbox.root)
        .output()
        .expect("CLI runs");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(1),
        "strict mode refuses a pack whose art is absent:\n{errors}"
    );
    assert!(
        errors.contains("missing-asset"),
        "and says WHY it refused:\n{errors}"
    );
}

#[test]
fn the_tool_lists_what_it_installs() {
    // An agent's first question is "what may I author?", and the answer must
    // not be "read the engine source".
    let output = Command::new(CLI)
        .arg("--list-schemas")
        .output()
        .expect("CLI runs");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        text.contains("character_catalog") && text.contains("characters"),
        "the schema and its owning capability are both named:\n{text}"
    );
}

/// A pack checked for a reduced engine profile (SDK-GAME SG3): `--without`
/// removes a capability and its schemas, so the shipped catalog, which needs
/// `characters`, is refused. The control is the same pack with no flag.
#[test]
fn a_pack_is_refused_for_a_composition_without_its_capability() {
    let sandbox = Sandbox::with_shipped_catalog("without_capability");
    let (code, text, _) = sandbox.validate(&[]);
    assert_eq!(code, 0, "control: the full composition admits the pack:\n{text}");
    let (code, text, _) = sandbox.validate(&["--without", "characters"]);
    assert_eq!(code, 1, "a composition without `characters` admitted its catalog:\n{text}");
    assert!(text.contains("character_catalog"), "the refusal names the schema it cannot read:\n{text}");
}

/// `--package-inputs` is what `scripts/package/package_asset_guard.py` reads to learn
/// which files the pack needs. The paths are the ones the SCHEMA resolved: a
/// music cue's section file is under the cue's `asset_root`, which no reader
/// of the bare `path:` field can know.
#[test]
fn package_inputs_are_the_paths_the_schemas_resolved() {
    let root = std::env::temp_dir().join("ambition_fast_validation/package_inputs");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("audio")).expect("temp pack");
    std::fs::write(
        root.join("audio/cues.ron"),
        r#"(
            cues: [(
                id: "siege",
                media: Inline(
                    asset_root: "audio/music/generated/siege",
                    bpm: 120.0,
                    beats_per_bar: 4.0,
                    sections: [(id: "loop", duration_beats: 16.0, looping: true,
                        sources: [(layer_id: "full", path: "adaptive/loop/loop.full.ogg")])],
                ),
                relative_volume: 1.0,
                layers: [(id: "full", slot: 0)],
                states: [(id: "loop", section_id: "loop", gains: [(layer_id: "full", gain: 1.0)])],
            )],
            encounter_bindings: [],
        )"#,
    )
    .expect("write cues");
    std::fs::write(
        root.join("pack.ron"),
        r#"(
            id: "inputs",
            version: "0.1.0",
            namespace: "inputs",
            requires: [],
            sources: [(path: "audio/cues.ron", schema: "music_cue_catalog", version: 2)],
        )"#,
    )
    .expect("write manifest");

    let output = Command::new(CLI)
        .arg(&root)
        .args(["--no-asset-check", "--package-inputs"])
        .output()
        .expect("CLI runs");
    let text = String::from_utf8_lossy(&output.stdout);
    let errors = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "the pack compiles:\n{errors}"
    );
    assert_eq!(
        text,
        "source\taudio/cues.ron\n\
         asset\taudio/music/generated/siege/adaptive/loop/loop.full.ogg\tinputs:music_cue/siege\n",
        "one tab-separated line per source and per asset, and nothing else"
    );
}

#[test]
fn art_inspection_reports_missing_music_without_hiding_characters() {
    let sandbox = Sandbox::with_shipped_catalog("stale_music_registry");
    let manifest = sandbox.root.join("pack.ron");
    let text = std::fs::read_to_string(&manifest).unwrap().replace(
        "sources: [",
        r#"sources: [
            (path: "data/boss.ron", schema: "boss_encounter", version: 1),
            (path: "data/profiles.ron", schema: "boss_profiles", version: 2),
            (path: "data/music.ron", schema: "music_registry", version: 1),
        "#,
    );
    std::fs::write(manifest, text).unwrap();
    std::fs::write(
        sandbox.root.join("data/boss.ron"),
        include_str!("../../../game/ambition_content/assets/data/boss_encounters/gram_reaper_boss.ron"),
    ).unwrap();
    std::fs::write(
        sandbox.root.join("data/profiles.ron"),
        r#"{ "gram_reaper_boss": (
            id: "gram_reaper_boss", character: "npc_gram_reaper",
            movement: StationaryGiant(sway_amplitude: 0.0, sway_frequency: 0.0, speed: 0.0),
            strike_speed_scale: 1.0,
            attack_pattern: Cycle(attacks: [], windup_s: 0.0, active_s: 0.0, cooldown_s: 0.0),
            attack_damage: 0, body_damage: 0,
            macro_tuning: (
                too_close_distance: 0.0, too_far_distance: 0.0, engage_distance: 0.0,
                approach_duration_s: 0.0, retreat_duration_s: 0.0, engage_max_duration_s: 0.0,
                approach_speed_scale: 1.0, retreat_speed_scale: 1.0, retreat_distance: 0.0,
            ),
        ) }"#,
    ).unwrap();
    std::fs::write(
        sandbox.root.join("data/music.ron"),
        r#"(default_track: "existing", tracks: [(id: "existing", display_name: "Existing")])"#,
    ).unwrap();

    let (code, strict, _) = sandbox.validate(&[]);
    assert_ne!(code, 0);
    assert!(strict.contains("[unresolved-reference]") && strict.contains("gram_reaper_boss"), "{strict}");

    let output = Command::new(CLI)
        .arg(&sandbox.root)
        .args(["--inspect-art", "--no-asset-check"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!report["characters"].as_array().unwrap().is_empty());
    assert!(report["warnings"].as_array().unwrap().iter().any(|warning| {
        warning.as_str().is_some_and(|text| text.contains("gram_reaper_boss")
            && text.contains("[unresolved-reference]"))
    }));
}

#[test]
fn scoped_art_inspection_reads_world_edits_without_generated_assets_or_a_rebuild() {
    let sandbox = Sandbox::with_shipped_catalog("world_asset_scope");
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../game/ambition_content/assets/worlds/dinosaur.ldtk");
    let mut world: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(source).unwrap()).unwrap();
    std::fs::create_dir_all(sandbox.root.join("worlds")).unwrap();
    let path = sandbox.root.join("worlds/trail.ldtk");
    std::fs::write(&path, serde_json::to_vec(&world).unwrap()).unwrap();
    std::fs::write(sandbox.root.join("data/worlds.ron"), r#"(
        entry_room: "primeval_run", worlds: [(id: "world.trail", file: "trail.ldtk", required: true)],
    )"#).unwrap();
    let manifest = sandbox.root.join("pack.ron");
    let text = std::fs::read_to_string(&manifest).unwrap().replace(
        "sources: [", "sources: [(path: \"data/worlds.ron\", schema: \"world_manifest\", version: 1),");
    std::fs::write(manifest, text).unwrap();
    let inspect = || {
        let output = Command::new(CLI).arg(&sandbox.root).args(["--inspect-art", "--no-asset-check"])
            .output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(report["scope"]["room_failures"], serde_json::json!([]));
        report
    };
    let before = inspect();
    assert!(!before["scope"]["rooms"].as_object().unwrap().is_empty());
    let field = world["levels"].as_array_mut().unwrap().iter_mut()
        .flat_map(|level| level["layerInstances"].as_array_mut().unwrap())
        .flat_map(|layer| layer["entityInstances"].as_array_mut().unwrap())
        .flat_map(|entity| entity["fieldInstances"].as_array_mut().unwrap())
        .find(|field| field["__identifier"] == "character_id").unwrap();
    field["__value"] = "scope_probe_character".into();
    std::fs::write(path, serde_json::to_vec(&world).unwrap()).unwrap();
    let after = inspect();
    assert_ne!(before["scope"]["rooms"], after["scope"]["rooms"]);
    assert!(after["scope"]["rooms"].to_string().contains("scope_probe_character"));
    assert!(after["sheets"].as_object().unwrap().is_empty());
}

/// A shot that names a look which is not there is refused, with the looks that
/// are, and an item with no picture is told.
#[test]
fn an_item_is_checked_for_its_shot_and_its_picture() {
    let root = std::env::temp_dir().join("ambition_fast_validation/held_items");
    std::fs::create_dir_all(&root).expect("temp pack");
    let checked = |visual: &str| {
        std::fs::write(root.join("pack.ron"), r#"(id: "gun", version: "0.1.0", namespace: "gun", requires: [], sources: [
            (path: "looks.ron", schema: "projectile_visuals", version: 1), (path: "items.ron", schema: "held_items", version: 1)])"#).expect("the pack");
        std::fs::write(root.join("looks.ron"), r#"{"pepper": (source: SolidColor(rgba: (1.0, 0.5, 0.2, 1.0)), size: FixedWidth(9.0),
            rotation: FlipToTravel, debug_tint: (1.0, 0.5, 0.2, 1.0), label: "pepper", expiry_vfx: None)}"#).expect("the looks");
        std::fs::write(root.join("items.ron"),
            format!(r#"{{"pepperbox": (like: "engine.gun", ranged: Some((visual: Some("{visual}"))))}}"#)).expect("the items");
        let run = Command::new(CLI).arg(&root).arg("--no-asset-check").output().expect("the CLI runs");
        (run.status.success(), String::from_utf8_lossy(&run.stderr).into_owned())
    };
    let (passed, told) = checked("pepper");
    assert!(passed && told.contains("`pepperbox` has no `held_item_art` row"), "{told}");
    let (passed, told) = checked("peper");
    assert!(!passed && told.contains("peper") && told.contains("pepper"), "{told}");
}
