//! Every telegraph cue a boss pattern names is a sound the SFX renderer makes.
//!
//! A telegraph's `cue` plays once on the tell's rising edge, through the
//! open-ended `SfxMessage::Play { id, .. }` path. An id the bank does not hold
//! plays NOTHING and says nothing, so a typo'd or never-authored cue is a
//! silent tell, and half of what tells two moves apart (`TelegraphSpec`) is
//! gone. The bank is a build product (`scripts/regen/sfx.sh`); its source is
//! one recipe per cue under `tools/ambition_sfx_renderer/sounds/active/`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ambition_boss_encounter::pattern::profile::BossBehaviorProfile;
use ambition_characters::brain::boss_pattern::{BossAttackPattern, BossPatternStep};
use ambition_content::bosses::boss_profiles_ron;

fn recipes() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/ambition_sfx_renderer/sounds/active")
}

fn cues_in(steps: &[BossPatternStep], out: &mut BTreeSet<String>) {
    for step in steps {
        match step {
            BossPatternStep::Telegraph { telegraph: Some(spec), .. } => {
                out.extend(spec.cue.iter().cloned());
            }
            BossPatternStep::Select { table } => {
                for arm in table {
                    cues_in(&arm.steps, out);
                }
            }
            _ => {}
        }
    }
}

#[test]
fn every_boss_telegraph_cue_has_a_recipe() {
    let profiles: std::collections::BTreeMap<String, BossBehaviorProfile> =
        ron::from_str(&boss_profiles_ron()).expect("boss_profiles.ron parses");
    let mut cues = BTreeSet::new();
    for profile in profiles.values() {
        if let BossAttackPattern::Scripted { phase1, phase2, enrage } = &profile.attack_pattern {
            for pattern in [phase1, phase2, enrage] {
                cues_in(&pattern.steps, &mut cues);
                for stance in pattern.stances.values() {
                    cues_in(stance, &mut cues);
                }
            }
        }
    }
    // Anti-vacuity: the T-rex alone tells with a dozen.
    assert!(cues.len() >= 12, "only {} telegraph cues were found: the walk is broken", cues.len());
    if !recipes().is_dir() {
        // A checkout without the renderer submodule cannot answer.
        eprintln!("no SFX recipes at {}: nothing to compare", recipes().display());
        return;
    }
    let registry = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../ambition_content_library/authored/runtime/audio/sfx_registry.ron"),
    )
    .expect("the SFX registry is readable");
    use ambition_content_modules::{inugami, mockingbird, morinu, trex};
    for list in [&trex::VOICE[..], &trex::BODY[..], &mockingbird::SOUNDS[..],
                 &inugami::SOUNDS[..], &morinu::SOUNDS[..]] {
        cues.extend(list.iter().map(|name| name.to_string()));
    }
    let recipes = recipe_ids();
    let missing: Vec<&String> =
        cues.iter()
            .filter(|cue| !recipes.contains(*cue) && !recipes.contains(&format!("{cue}.01")))
            // A few cues are a tone of the authored registry, not a recipe.
            .filter(|cue| !registry.contains(&format!("id: Some(\"{cue}\")")))
            .collect();
    assert!(missing.is_empty(), "telegraph cues with no recipe, which play silence: {missing:?}");
}

/// The `id` of every recipe under `sounds/active`, at any depth: a VFX's
/// companion cues live in `vfx/<owner>/`, named by their file, not their id.
fn recipe_ids() -> BTreeSet<String> {
    fn walk(dir: &std::path::Path, out: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).expect("the recipes are readable").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.to_string_lossy().ends_with(".sfx.yaml") {
                let text = std::fs::read_to_string(&path).expect("a recipe is readable");
                if let Some(id) = text.lines().find_map(|line| line.strip_prefix("id: ")) {
                    out.insert(id.trim().to_string());
                }
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(&recipes(), &mut out);
    out
}
