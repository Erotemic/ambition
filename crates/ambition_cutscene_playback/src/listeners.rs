//! The roles of a scene look at the one who speaks.

use ambition_characters::actor::CharacterForm;
use ambition_cutscene::{ActiveCutscene, CutsceneBeat, PlayingCutscene};
use ambition_platformer2d_actor::body::attention::{AttentionClaims, AttentionSource};
use ambition_platformer2d_core::BodyKinematics;
use ambition_platformer2d_shared_tangle::lifecycle::LiveRooms;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use bevy::prelude::*;

/// How near the speaker a role stands to look at it (px).
const HEARS_AT: f32 = 300.0;

/// Who spoke last in a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Speaker<'a> {
    Role(&'a str),
    /// The character of a dialogue line, by its catalog id.
    Character(&'a str),
}

/// The one who spoke the last line that the scene has come to.
fn speaker(scene: &PlayingCutscene) -> Option<Speaker<'_>> {
    let runtime = &scene.runtime;
    let come_to = runtime.script.beats.len().min(runtime.beat_index + 1);
    runtime.script.beats[..come_to].iter().rev().find_map(|beat| match beat {
        CutsceneBeat::Say { role, .. } => Some(Speaker::Role(role)),
        CutsceneBeat::Dialogue { speaker_character_id, .. } => {
            Some(Speaker::Character(speaker_character_id.as_str()))
        }
        _ => None,
    })
}

/// Each role of a scene attends to the role that spoke last, and that one to the
/// nearest of the others. `actor.face` and `actor.pose` win over it, and a role that
/// walks keeps its way. A line of nobody in the cast turns nobody. (sim)
pub fn listen_to_the_scenes(
    active: Res<ActiveCutscene>,
    rooms: LiveRooms,
    bodies: Query<(Entity, &SimId, &CharacterForm, &BodyKinematics)>,
    claims: Option<ResMut<AttentionClaims>>,
) {
    let Some(mut claims) = claims else { return };
    for scene in active.iter().filter(|scene| !scene.runtime.skipping) {
        let Some(speaker) = speaker(scene) else { continue };
        // In the order of the roles, so that each peer picks the same one.
        let cast: Vec<_> = scene
            .roles
            .iter()
            .filter_map(|(role, id)| {
                let (body, _, form, kin) = bodies.iter().find(|(_, other, ..)| other.as_str() == id)?;
                let here = scene.room.is_none() || rooms.of(body).map(|room| room.ordinal()) == scene.room;
                here.then_some((role.as_str(), body, form.id(), kin.pos))
            })
            .collect();
        let speaks = cast.iter().find(|(role, _, form, _)| match speaker {
            Speaker::Role(name) => *role == name,
            Speaker::Character(id) => *form == id,
        });
        let Some(&(_, speaks, _, at)) = speaks else { continue };
        let listeners = cast.iter().filter(|(_, body, _, pos)| *body != speaks && pos.distance(at) <= HEARS_AT);
        for (_, body, ..) in listeners.clone() {
            claims.claim(*body, speaks, at, AttentionSource::Scene);
        }
        if let Some((_, nearest, _, pos)) = listeners.min_by(|a, b| a.3.distance(at).total_cmp(&b.3.distance(at))) {
            claims.claim(speaks, *nearest, *pos, AttentionSource::Scene);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_cutscene::{CutsceneRuntime, CutsceneScript};

    /// The last line decides, a camera beat after it changes nothing, and a line that
    /// the scene has not come to does not count.
    #[test]
    fn the_last_line_says_who_speaks() {
        let say = |role: &str| CutsceneBeat::Say { role: role.into(), text: "Hello".into() };
        let line = CutsceneBeat::Dialogue { speaker: String::new(), text: "Yes".into(), speaker_character_id: "npc_bob".into() };
        let wait = CutsceneBeat::Wait { seconds: 1.0 };
        let mut scene = PlayingCutscene::new(
            CutsceneRuntime::new(CutsceneScript::new("s", vec![wait.clone(), say("alice"), wait.clone(), line, wait])), None,
        );
        let mut heard = Vec::new();
        for beat in 0..5 {
            scene.runtime.beat_index = beat;
            heard.push(speaker(&scene).map(|speaker| format!("{speaker:?}")));
        }
        let (alice, bob) = (Some("Role(\"alice\")".to_owned()), Some("Character(\"npc_bob\")".to_owned()));
        assert_eq!(heard, [None, alice.clone(), alice, bob.clone(), bob]);
    }
}
