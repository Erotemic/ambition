//! What an author learns about the scenes: where the art or the places do not
//! allow the right picture. Advice only: each scene plays.

use std::collections::BTreeSet;

use ambition_characters::actor::character_catalog::CharacterCatalog;
use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
use ambition_platformer2d::sprite_sheet::{
    character::{
        sheets::{try_load_spec_for_target, SheetTuning},
        social::{social_row, SocialDraw, TALK},
        CharacterSheetSpec, Posture,
    },
    SpriteContent,
};
use ambition_platformer2d::world::{placements::PlacementRecord, rooms::RoomSpec};

use super::{talks::GROUP_REACH, Look, OverheardScene};

fn character_of(record: &PlacementRecord) -> Option<&str> {
    match &record.schema {
        PlacementSchema::Interactable(spec) => match &spec.kind {
            InteractionKindSpec::Npc { character_id, .. } => character_id.as_deref(),
            _ => None,
        },
        _ => None,
    }
}

/// The placements in `room` that can be `speaker`.
fn placements<'a>(room: &'a RoomSpec, speaker: &str) -> Vec<&'a PlacementRecord> {
    room.placements.iter().filter(|record| match speaker.strip_prefix('@') {
        Some(id) => record.id.as_str() == id,
        None => character_of(record) == Some(speaker),
    }).collect()
}

/// The advice for the authored scenes. `has_a_life`: a character whose day can bring
/// it to its partner.
pub(crate) fn advice(
    scenes: &[OverheardScene],
    rooms: &[RoomSpec],
    catalog: &CharacterCatalog,
    sprites: &SpriteContent,
    has_a_life: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut out = Vec::new();
    // No sheet is read where the art is not published.
    let sheet = |character: &str| -> Option<CharacterSheetSpec> {
        try_load_spec_for_target(sprites, catalog.get(character)?.manifest_target()?, &SheetTuning::default())
    };
    for scene in scenes {
        let here: Vec<&RoomSpec> = rooms.iter().filter(|room| {
            !room.metadata.gallery && scene.speakers.iter().all(|speaker| !placements(room, speaker).is_empty())
        }).collect();
        let mut told = BTreeSet::new();
        for speaker in &scene.speakers {
            let placed = rooms.iter().flat_map(|room| placements(room, speaker)).next();
            if speaker.starts_with('@') && placed.is_none() {
                out.push(format!("overheard scene `{}`: no `NpcSpawn` has the id `{}`, so the scene never plays", scene.id, &speaker[1..]));
            }
            let character = placed.and_then(character_of).unwrap_or(speaker);
            let Some(spec) = sheet(character) else { continue };
            let posture = scene.posture(speaker)
                .or_else(|| Posture::of_row(placed?.starts.pose.as_deref()?))
                .unwrap_or(Posture::Standing);
            if posture != Posture::Asleep && social_row(&spec, posture, TALK) == SocialDraw::Rest && told.insert(character.to_owned()) {
                out.push(format!(
                    "overheard scene `{}`: the sheet of `{character}` has no `talk` row, so the body only idles while it speaks; \
                     add the row to its art", scene.id));
            }
            for (_, act) in scene.acts.iter().filter(|(line, _)| scene.lines.get(*line).is_some_and(|(who, _)| who == speaker)) {
                if !spec.row_names().any(|row| row == act) {
                    let has: Vec<&str> = spec.row_names().filter(|row| matches!(*row, "nod" | "shrug" | "wave" | "point") || row.starts_with("talk")).collect();
                    out.push(format!("overheard scene `{}`: the sheet of `{character}` has no `{act}` row; it has {has:?}", scene.id));
                }
            }
        }
        for (speaker, staged) in &scene.stage {
            if let Some(Look::At(name)) = &staged.look {
                if !here.is_empty() && here.iter().all(|room| placements(room, name).is_empty()) {
                    out.push(format!("overheard scene `{}`: `{speaker}` looks at `{name}`, who is not there; the scene has {:?}", scene.id, scene.speakers));
                }
            }
        }
        let moves = |speaker: &String| has_a_life(speaker);
        // The story brings the people of a gated scene together.
        if scene.far || !scene.requires.is_empty() || scene.speakers.iter().any(moves) {
            continue;
        }
        for room in here {
            for speaker in &scene.speakers {
                let middle = |record: &PlacementRecord| (record.aabb.min + record.aabb.max) * 0.5;
                let nearest = placements(room, speaker).into_iter().flat_map(|me| {
                    scene.speakers.iter().filter(move |other| *other != speaker).flat_map(|other| placements(room, other))
                        .map(move |other| middle(me).distance(middle(other)))
                }).fold(f32::INFINITY, f32::min);
                if nearest.is_finite() && nearest > GROUP_REACH {
                    out.push(format!(
                        "overheard scene `{}`: in `{}`, `{speaker}` stands {nearest:.0} px from the nearest other speaker, so they do not look \
                         like people who talk; move them to 56 to 110 px, or state `far: true` if they call to each other", scene.id, room.id));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// The people of Mara Town stand where their talks look right, and every named
    /// placement is there.
    #[test]
    fn the_scenes_of_mara_town_need_no_advice() {
        let sprites = ambition_platformer2d::sprite_sheet::test_support::shared_sprites();
        let report = crate::content_validation::validate_embedded_content_graph(&sprites);
        let advice: Vec<&String> = report.warnings.iter().filter(|line| line.contains("overheard scene")).collect();
        println!("{advice:#?}");
        assert!(!advice.iter().any(|line| line.contains("mara_")), "{advice:#?}");
    }
}
