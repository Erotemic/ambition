//! The image of a body's outline: its body and what it wears, without what it
//! holds, its wings and the effects in its art. A second cell of the impostor
//! atlas, taken only while something reads it (an aura, a fire) and the frame
//! has a part to leave out.

use super::*;

pub(super) struct Outline {
    /// Stands at the cell's feet; parent of the slots.
    pub owner: Entity,
    pub impostor: Impostor,
    pub frame: Option<(BakedFrame, FrameInSprite)>,
    slots: Vec<Entity>,
    /// What the slots hold, and where.
    shown: Vec<PartDraw>,
    place: Option<Vec3>,
}

pub(super) fn drop(commands: &mut Commands, atlas: &mut RiggedImpostorAtlas, presentation: &mut RiggedPresentation) {
    if let Some(outline) = presentation.outline.take() {
        atlas.give(&outline.impostor);
        commands.entity(outline.owner).try_despawn();
    }
}

/// Take or give back the outline's cell for this frame.
pub(super) fn keep(
    commands: &mut Commands,
    impostors: &mut ImpostorAssets,
    presentation: &mut RiggedPresentation,
    sample: &RiggedLocalSample,
    fresh_pages: &mut Vec<(usize, usize)>,
) {
    let flipbook = &presentation.pages.flipbook;
    let body = presentation.impostor.filter(|_| {
        // A body with an outline keeps it through the frames that draw
        // nothing else, so a sword out for one row does not trade cells.
        presentation.outline_hold > 0
            && (presentation.outline.is_some()
                || sample.parts().is_some_and(|draws| draws.iter().any(|draw| !flipbook.in_outline(draw))))
    });
    match (body, &presentation.outline) {
        (Some(body), None) => {
            let count = flipbook.max_draws();
            let (page, cell, fresh) = take_cell(commands, impostors, body.class);
            if fresh {
                fresh_pages.push((body.class, page));
            }
            let owner = commands
                .spawn((Name::new("rigged outline"), Transform::default(), Visibility::Inherited))
                .id();
            let slots = (0..count)
                .map(|_| {
                    commands
                        .spawn((
                            RiggedPartSlot,
                            Sprite::default(),
                            Anchor::default(),
                            Transform::default(),
                            Visibility::Hidden,
                            RenderLayers::layer(RIGGED_IMPOSTOR_LAYER),
                            ChildOf(owner),
                        ))
                        .id()
                })
                .collect();
            presentation.outline = Some(Outline {
                owner,
                impostor: Impostor { page, cell, ..body },
                frame: None,
                slots,
                shown: Vec::new(),
                place: None,
            });
        }
        (None, Some(_)) => drop(commands, &mut impostors.atlas, presentation),
        _ => {}
    }
}

/// Draw the outline's parts of `draws` into its cell. `true` when the cell
/// must be drawn again.
pub(super) fn draw(
    commands: &mut Commands,
    presentation: &mut RiggedPresentation,
    draws: &[PartDraw],
    place: Vec3,
    image: Option<(BakedFrame, FrameInSprite)>,
    slots: &mut Slots,
) -> bool {
    let flipbook = presentation.pages.flipbook.clone();
    let Some(mut outline) = presentation.outline.take() else { return false };
    let of_body = || draws.iter().filter(|draw| flipbook.in_outline(draw));
    // Slots spawned this frame are not there to write yet.
    let there = outline.slots.first().is_none_or(|slot| slots.contains(*slot));
    let changed = there && (outline.place != Some(place) || !outline.shown.iter().eq(of_body()));
    if changed {
        if outline.place != Some(place) {
            commands.entity(outline.owner).try_insert(Transform::from_translation(place));
            outline.place = Some(place);
        }
        outline.shown.clear();
        outline.shown.extend(of_body().copied());
        write_slots_of(presentation, &outline.slots, &outline.shown, slots, |draw| part_color(draw, LinearRgba::WHITE));
    }
    outline.frame = image.filter(|_| there);
    presentation.outline = Some(outline);
    changed
}
