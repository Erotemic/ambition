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

/// The newest line comes first. A camera beat does not change the speaker.
fn lines(scene: &PlayingCutscene) -> impl Iterator<Item = (Speaker<'_>, Option<&str>)> {
    let runtime = &scene.runtime;
    let come_to = runtime.script.beats.len().min(runtime.beat_index + 1);
    runtime.script.beats[..come_to].iter().rev().filter_map(|beat| match beat {
        CutsceneBeat::Say { role, to, .. } => Some((Speaker::Role(role), to.as_deref())),
        CutsceneBeat::Dialogue { speaker_character_id, to, .. } => {
            Some((Speaker::Character(speaker_character_id.as_str()), to.as_deref()))
        }
        _ => None,
    })
}

use ambition_characters::actor::BodyHealth;
use ambition_characters::control::{ControlHold, ControlHolds, DrivingParticipant};

type Bodies<'w, 's> = Query<'w, 's, (
    Entity, &'static SimId, &'static CharacterForm, &'static BodyKinematics,
    Option<&'static BodyHealth>, Has<DrivingParticipant>, Option<&'static ControlHolds>,
)>;

/// The cast watches the speaker. The speaker answers the previous role unless
/// the line names its listener. A scene without roles uses the nearest pair.
pub fn listen_to_the_scenes(
    active: Res<ActiveCutscene>,
    rooms: LiveRooms,
    bodies: Bodies,
    claims: Option<ResMut<AttentionClaims>>,
) {
    let Some(mut claims) = claims else { return };
    for scene in active.iter().filter(|scene| !scene.runtime.skipping) {
        let mut heard = lines(scene);
        let Some((speaker, to)) = heard.next() else { continue };
        let present = || bodies.iter().filter(|(body, _, _, _, health, ..)| {
            health.is_none_or(|health| health.alive())
                && (scene.room.is_none() || rooms.of(*body).map(|room| room.ordinal()) == scene.room)
        });
        if scene.roles.is_empty() {
            let Speaker::Character(who) = speaker else { continue };
            let mut pairs = Vec::new();
            for (body, id, _, kin, _, _, _) in present().filter(|b| b.2.id() == who) {
                for (player, pid, _, other, _, _, holds) in present().filter(|b| b.5 && b.0 != body) {
                    if rooms.of(player) != rooms.of(body) { continue }
                    let distance = kin.pos.distance(other.pos);
                    if distance <= HEARS_AT {
                        let held = holds.is_some_and(|holds| holds.holds(ControlHold::Cutscene));
                        pairs.push((distance, id, pid, body, kin.pos, player, other.pos, held));
                    }
                }
            }
            if let Some((_, _, _, body, at, player, pos, held)) = pairs.into_iter()
                .min_by(|a,b| a.0.total_cmp(&b.0).then_with(|| (a.1,a.2).cmp(&(b.1,b.2))))
            {
                claims.claim(body, player, pos, AttentionSource::Scene);
                if held {
                    claims.claim(player, body, at, AttentionSource::Scene);
                }
            }
            continue;
        }
        let cast: Vec<_> = scene.roles.iter().filter_map(|(role, id)| {
            let (body, _, form, kin, ..) = present().find(|(_, other, ..)| other.as_str() == id)?;
            Some((role.as_str(), body, form.id(), kin.pos))
        }).collect();
        let member = |who: Speaker| cast.iter().position(|(role, _, form, _)| match who {
            Speaker::Role(name) => *role == name,
            Speaker::Character(id) => *form == id,
        });
        let Some(index) = member(speaker) else { continue };
        let (_, speaks, _, at) = cast[index];
        let listeners = cast.iter().filter(|(_, body, _, pos)| *body != speaks && pos.distance(at) <= HEARS_AT);
        for (_, body, ..) in listeners.clone() {
            claims.claim(*body, speaks, at, AttentionSource::Scene);
        }
        let target = match to {
            Some("player") => present().filter(|b| b.5 && b.0 != speaks && rooms.of(b.0) == rooms.of(speaks))
                .min_by(|a,b| a.3.pos.distance(at).total_cmp(&b.3.pos.distance(at)).then(a.1.cmp(b.1)))
                .map(|b| (b.0, b.3.pos)),
            other => {
                let selected = match other {
                    Some(role) => member(Speaker::Role(role)),
                    None => heard.filter_map(|(who, _)| member(who)).find(|i| *i != index),
                };
                selected.map(|i| &cast[i])
                    .or_else(|| listeners.min_by(|a,b| a.3.distance(at).total_cmp(&b.3.distance(at))))
                    .map(|(_, body, _, pos)| (*body, *pos))
            }
        };
        if let Some((listener, pos)) = target.filter(|(body, _)| *body != speaks) {
            claims.claim(speaks, listener, pos, AttentionSource::Scene);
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
        let say = |role: &str| CutsceneBeat::Say { to: None, role: role.into(), text: "Hello".into() };
        let line = CutsceneBeat::Dialogue { to: None, speaker: String::new(), text: "Yes".into(), speaker_character_id: "npc_bob".into() };
        let wait = CutsceneBeat::Wait { seconds: 1.0 };
        let mut scene = PlayingCutscene::new(
            CutsceneRuntime::new(CutsceneScript::new("s", vec![wait.clone(), say("alice"), wait.clone(), line, wait])), None,
        );
        let mut heard = Vec::new();
        for beat in 0..5 {
            scene.runtime.beat_index = beat;
            heard.push(lines(&scene).next().map(|(speaker, _)| format!("{speaker:?}")));
        }
        let (alice, bob) = (Some("Role(\"alice\")".to_owned()), Some("Character(\"npc_bob\")".to_owned()));
        assert_eq!(heard, [None, alice.clone(), alice, bob.clone(), bob]);
    }
}
