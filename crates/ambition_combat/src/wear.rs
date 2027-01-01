//! Wearing by request: a conversation's `<<transform "id">>` makes the
//! character being talked to wear another catalog character.
//!
//! A character with a transform is one character with more than one look
//! (Jeff Hinter and his armor, Mary-O and her grown forms, Sanic and Super
//! Sanic). Each look is a catalog row with its own sheet, and the body wears
//! one of them at a time ([`CharacterForm`]). A game changes the worn row by
//! its own rules (a power-up, a technique). This request is the same change,
//! asked for by a conversation: the hall of characters uses it to show each
//! look of a character on the one body that stands there.
//!
//! The request changes [`CharacterForm`] and asks for the template to be
//! applied again ([`RecharacterizeBody`]). It does not change what the body
//! is to talk to: its conversation stays the one authored on its placement.
//!
//! The new look uses its `transform_clip` or the sheet's `transform` row.
//! The beat ([`TransformBeatRequested`]) lasts for the duration of that
//! row. If the sheet has no such row, the body changes at once.
//!
//! ⭐ ADMITTED AGAINST THE SESSION'S CAST (FORM-REBIND). The look and its
//! sheet are resolved in the cast this session was prepared with
//! ([`SessionCast`](ambition_characters::prepared::SessionCast)), before the
//! form is written or a beat is asked for. A content reload can publish a
//! newer catalog while the session still plays the older cast; a look only
//! the newer one has is refused here, whole, and the beat never reads the
//! newer sheet while the mechanics apply the older form.

use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_characters::actor::{CharacterForm, RecharacterizeBody, WornSkin};
use ambition_entity_catalog::CharacterId;
use ambition_platformer2d_shared_tangle::lifecycle::{LiveBodies, LiveBodyId};
use ambition_sprite_sheet::character::sheets::AuthoredSheets;
use ambition_sprite_sheet::character::CharacterAnim;
use bevy::prelude::*;

use crate::transform_beat::{TransformBeatPolicy, TransformBeatRequested};

/// A conversation asked one body to wear a catalog character, by live
/// identity.
///
/// Routed by identity for the reason the actor kernel's `ChallengeRequested`
/// is: the narrative ledger releases it again on every replay of its tick, and
/// an `Entity` is not stable across that.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct WearRequested {
    /// The body that changes: the one being talked to.
    pub body: LiveBodyId,
    /// The catalog row it wears from now on.
    pub character: CharacterId,
}

/// Wear the character a conversation asked for. (sim)
///
/// A request that names no live body, a body that wears nothing, or a
/// character the session's prepared cast does not hold is refused with a log
/// and changes nothing: no form is written and no beat is asked for, so the
/// body and its active beats are as they were. A body that already wears the
/// character is left as it is.
///
/// The body is untouchable while it plays the arrival row of its new
/// look (`arrival_beat`), read from the sheet the admitted cast names.
pub fn apply_wear_requests(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: Commands,
    mut requests: ReplayMessageReader<WearRequested>,
    ids: LiveBodies,
    cast: ambition_characters::prepared::SessionCast,
    authored: Option<Res<AuthoredSheets>>,
    mut worn: Query<(&mut CharacterForm, Option<&WornSkin>)>,
) {
    for request in requests.read() {
        let Some(entity) = ids.entity_of(&request.body) else {
            warn!(
                target: "ambition_combat::wear",
                "a transform of {} names no live body; ignoring",
                request.body,
            );
            continue;
        };
        let Ok((mut worn, skin)) = worn.get_mut(entity) else {
            warn!(
                target: "ambition_combat::wear",
                "{} wears no character; ignoring the transform",
                request.body,
            );
            continue;
        };
        if let Err(refusal) = wear_look(
            &mut commands,
            entity,
            &request.character,
            cast.get(),
            &sprite_content,
            authored.as_deref(),
            &mut worn,
            skin,
        ) {
            warn!(target: "ambition_combat::wear", "refusing the transform of {}: {refusal}", request.body);
        }
    }
}

/// Why [`wear_look`] changed nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WearRefusal {
    /// The session's prepared cast does not hold the look.
    NotInTheCast(CharacterId),
}

impl std::fmt::Display for WearRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInTheCast(id) => write!(f, "the session's cast has no character `{}`", id.as_str()),
        }
    }
}

/// Put the look `character` on the body `entity`, which wears `worn` (and
/// `skin`). The one change of a worn look: a conversation's `<<transform>>`
/// ([`apply_wear_requests`]) and a special's change of form
/// (`ambition.body.change_form`) both make it here.
///
/// The look is admitted against the session's cast (`cast`) before anything
/// is written. A skin of the worn character is put on as a skin; any other
/// look becomes the body's [`CharacterForm`], its template is applied again
/// on the next tick ([`RecharacterizeBody`]). If the sheet has the arrival
/// row, the body plays it ([`TransformBeatRequested`]). A body
/// that already wears `character` is left as it is.
#[allow(clippy::too_many_arguments)]
pub fn wear_look(
    commands: &mut Commands,
    entity: Entity,
    character: &CharacterId,
    cast: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    authored: Option<&AuthoredSheets>,
    worn: &mut CharacterForm,
    skin: Option<&WornSkin>,
) -> Result<(), WearRefusal> {
    put_on(commands, entity, character, cast, worn, skin, |look| {
        arrival_beat(sprite_content, authored, look)
    })
}

/// [`wear_look`], with the beat the body plays on its arrival given by the
/// game instead of read from the arrival row: a game whose change
/// of form has a clip, a length or a hold of its own (Mary-O's ladder and her
/// cosmic form). Everything else is [`wear_look`]'s: the admission against
/// the cast, the skin, the form and the template applied again.
#[allow(clippy::too_many_arguments)]
pub fn wear_look_with_beat(
    commands: &mut Commands,
    entity: Entity,
    character: &CharacterId,
    cast: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    worn: &mut CharacterForm,
    skin: Option<&WornSkin>,
    beat: TransformBeatPolicy,
) -> Result<(), WearRefusal> {
    put_on(commands, entity, character, cast, worn, skin, |_| Some(beat))
}

/// [`wear_look`] with no arrival beat at all: the body keeps whatever it was
/// doing, its swing included. For a change of form a game makes in the middle
/// of play (Mallory turning to Malice on her first strike), where a held pose
/// would eat the move that caused it.
#[allow(clippy::too_many_arguments)]
pub fn wear_look_in_stride(
    commands: &mut Commands,
    entity: Entity,
    character: &CharacterId,
    cast: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    worn: &mut CharacterForm,
    skin: Option<&WornSkin>,
) -> Result<(), WearRefusal> {
    put_on(commands, entity, character, cast, worn, skin, |_| None)
}

fn put_on(
    commands: &mut Commands,
    entity: Entity,
    character: &CharacterId,
    cast: Option<&ambition_characters::prepared::PreparedCharacterRegistry>,
    worn: &mut CharacterForm,
    skin: Option<&WornSkin>,
    beat: impl FnOnce(&ambition_characters::prepared::PreparedCharacterDefinition) -> Option<TransformBeatPolicy>,
) -> Result<(), WearRefusal> {
    let Some(admitted) = cast.and_then(|cast| cast.get(character.as_str())) else {
        return Err(WearRefusal::NotInTheCast(character.clone()));
    };
    if let Some(base) = &admitted.skin_of {
        if worn.character() == base {
            commands.entity(entity).try_insert(WornSkin(character.clone()));
        }
        return Ok(());
    }
    // A palette goes with the character through its forms: `<form>_<palette>`.
    let palette = skin
        .and_then(|skin| skin.id().strip_prefix(worn.id())?.strip_prefix('_'))
        .map(|palette| CharacterId::new(format!("{}_{palette}", character.as_str())))
        .filter(|look| cast.is_some_and(|cast| cast.get(look.as_str()).is_some()));
    if let Some(skin) = skin {
        let owned_generation = cast
            .and_then(|cast| cast.get(skin.id()))
            .is_some_and(|look| look.skin_of.as_ref() == Some(worn.character()));
        if owned_generation {
            commands.entity(entity).try_remove::<WornSkin>();
        }
    }
    if worn.character() == character {
        return Ok(());
    }
    *worn = CharacterForm(character.clone());
    let mut body = commands.entity(entity);
    if let Some(palette) = palette {
        body.try_insert(WornSkin(palette));
    }
    body.try_insert(RecharacterizeBody);
    if let Some(beat) = beat(admitted) {
        body.try_insert(TransformBeatRequested(beat));
    }
    Ok(())
}

/// Use the arrival row from the admitted look. A fallback such as idle
/// must not delay a change of form or make the body untouchable.
fn arrival_beat(
    sprite_content: &ambition_sprite_sheet::SpriteContent,
    authored: Option<&AuthoredSheets>,
    look: &ambition_characters::prepared::PreparedCharacterDefinition,
) -> Option<TransformBeatPolicy> {
    let spec = ambition_sprite_sheet::character::sheets::try_load_spec_for_target_authored(
        sprite_content,
        authored?,
        look.sheet.as_deref()?,
        &Default::default(),
    )?;
    let duration = if let Some(clip) = &look.transform_clip {
        let Some(seconds) = spec.named_clip_seconds(clip) else {
            bevy::log::warn!("The sheet {:?} has no transformation clip {clip:?}", look.sheet);
            return None;
        };
        seconds
    } else {
        spec.row_for_anim(CharacterAnim::Transform)?;
        spec.clip_seconds(CharacterAnim::Transform)
    };
    Some(TransformBeatPolicy {
        duration,
        anim: CharacterAnim::Transform,
        clock_scale: 1.0,
        untouchable: true,
        clip: look.transform_clip.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_characters::actor::character_catalog::{CharacterCatalog, CharacterCatalogData};
    use ambition_platformer2d_shared_tangle::sim_id::SimId;

    /// A character with one other look, and a character that is no look of it.
    fn catalog() -> CharacterCatalog {
        let row = |name: &str, form_of: &str| {
            format!(
                r#""{name}": (
                    display_name: "{name}",
                    manifest: "sprites/{name}.ron",
                    tier: MainHall,
                    body_kind: Standard,
                    composition: None,
                    default_brain: "idle",
                    default_action_set: "peaceful",
                    {form_of}
                ),"#
            )
        };
        let data: CharacterCatalogData = ron::from_str(&format!(
            r#"(
                brain_presets: {{ "idle": StandStill }},
                action_set_presets: {{ "peaceful": (move_style: Walk) }},
                characters: {{ {} {} }},
            )"#,
            row("scholar", ""),
            row("scholar_armored", r#"form_of: Some("scholar"),"#),
        ))
        .expect("the fixture catalog parses");
        CharacterCatalog::from_data(data)
    }

    /// The prepared cast of `names`, as a session would freeze it.
    fn cast_of(app: &mut App, names: &[&str]) {
        for name in names {
            ambition_characters::prepared::stage_authored_character(
                app,
                ambition_characters::actor::definition::CharacterDefinition::new(*name, *name, "fixture"),
                &Default::default(),
            )
            .expect("the fixture character stages");
        }
        ambition_characters::prepared::close_preparation_barrier(app.world_mut());
    }

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(ambition_sprite_sheet::test_support::shared_sprites());
        app.insert_resource(catalog());
        cast_of(&mut app, &["scholar", "scholar_armored"]);
        app.add_message::<WearRequested>();
        app.add_systems(Update, apply_wear_requests);
        app
    }

    /// FORM-REBIND: a look the published catalog has but the running
    /// session's cast does not is refused whole. The control is the same
    /// request with no session running, which the published cast admits.
    #[test]
    fn a_look_only_a_newer_cast_has_is_refused_before_anything_changes() {
        let frozen = {
            let mut older = App::new();
            cast_of(&mut older, &["scholar"]);
            older.world().resource::<ambition_characters::prepared::PreparedCharacterRegistry>().clone()
        };
        let worn_after = |session: bool| {
            let mut app = app();
            if session {
                app.insert_resource(ambition_characters::prepared::ActiveSessionCast(Some(frozen.clone())));
            }
            let body = app.world_mut().spawn((SimId::placement("exhibit"), CharacterForm::new("scholar"))).id();
            ask(&mut app, "exhibit", "scholar_armored");
            app.update();
            let asked = app.world().get::<RecharacterizeBody>(body).is_some()
                || app.world().get::<TransformBeatRequested>(body).is_some();
            (app.world().get::<CharacterForm>(body).unwrap().id().to_string(), asked)
        };
        assert_eq!(worn_after(false), ("scholar_armored".to_string(), true), "control: the published cast admits the look");
        assert_eq!(
            worn_after(true),
            ("scholar".to_string(), false),
            "a look the session's cast does not hold changed the body or asked for its template or beat"
        );
    }

    fn ask(app: &mut App, body: &str, character: &str) {
        app.world_mut().write_message(WearRequested {
            body: LiveBodyId::new(SimId::placement(body), None),
            character: CharacterId::new(character),
        });
    }

    /// A conversation's transform puts the other look on the body and asks
    /// for the template again; a second request for the same look asks for
    /// nothing; a look the catalog does not have changes nothing.
    #[test]
    fn a_wear_request_changes_the_worn_character_and_asks_for_its_template() {
        let mut app = app();
        let body = app
            .world_mut()
            .spawn((SimId::placement("exhibit"), CharacterForm::new("scholar")))
            .id();
        let worn = |app: &App| app.world().get::<CharacterForm>(body).unwrap().id().to_string();
        let asked = |app: &App| app.world().get::<RecharacterizeBody>(body).is_some();

        // Control: with no request the body keeps its look.
        app.update();
        assert_eq!(worn(&app), "scholar");
        assert!(!asked(&app));

        ask(&mut app, "exhibit", "scholar_armored");
        app.update();
        assert_eq!(worn(&app), "scholar_armored");
        assert!(asked(&app), "the template of the new look was not asked for");

        // The same look again: nothing to apply.
        app.world_mut().entity_mut(body).remove::<RecharacterizeBody>();
        ask(&mut app, "exhibit", "scholar_armored");
        app.update();
        assert!(!asked(&app), "a body that already wears the look was re-derived");

        // A look the catalog does not have.
        ask(&mut app, "exhibit", "scholar_in_a_hat");
        app.update();
        assert_eq!(worn(&app), "scholar_armored");
        assert!(!asked(&app));

        // And the way back.
        ask(&mut app, "exhibit", "scholar");
        app.update();
        assert_eq!(worn(&app), "scholar");
        assert_eq!(app.world().resource::<CharacterCatalog>().form_of("scholar_armored"), Some("scholar"));
        assert_eq!(
            app.world().resource::<CharacterCatalog>().forms_of("scholar").collect::<Vec<_>>(),
            vec!["scholar_armored"]
        );
    }
}
