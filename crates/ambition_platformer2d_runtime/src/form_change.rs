//! A special's change of form (`ambition.body.change_form`): the fighter
//! wears another look of its own character, as a conversation's
//! `<<transform>>` makes a body do, through the one wear
//! ([`ambition_combat::wear::wear_look`]).
//!
//! Not the conversation's road (`WearRequested`): that one is applied in the
//! dialogue capability, which a match need not have, and it names its body by
//! live identity for the narrative ledger. A special runs for its own body in
//! `technique_execution` and is replayed with the tick that pressed it.

use ambition_characters::actor::{CharacterForm, WornSkin};
use ambition_combat::extension::ChangeFormPort;
use ambition_entity_catalog::CharacterId;
use ambition_extension_host::{ExtensionAppExt, ExtensionOutbox};
use ambition_extension_sdk::phases::TECHNIQUE_EXECUTION;
use ambition_sprite_sheet::character::sheets::AuthoredSheets;
use bevy::prelude::*;

pub fn install(app: &mut App) {
    app.install_extension_submitted_request::<ChangeFormPort, _>(
        TECHNIQUE_EXECUTION,
        "ambition_platformer2d_runtime",
        lower_form_changes,
    );
}

/// The character a look is of: the one its prepared definition names in
/// `form_of`, or itself.
pub fn character_of<'a>(
    cast: Option<&'a ambition_characters::prepared::PreparedCharacterRegistry>,
    row: &'a str,
) -> &'a str {
    cast.and_then(|cast| cast.get(row)?.form_of.as_deref()).unwrap_or(row)
}

/// Put on each body the look its special asked for, when the look is one of
/// its own character's (see the port card).
#[allow(clippy::too_many_arguments)]
pub fn lower_form_changes(
    mut outbox: ResMut<ExtensionOutbox>,
    mut commands: Commands,
    cast: ambition_characters::prepared::SessionCast,
    sprite_content: Res<ambition_sprite_sheet::SpriteContent>,
    authored: Option<Res<AuthoredSheets>>,
    mut worn: Query<(&mut CharacterForm, Option<&WornSkin>)>,
) {
    for submitted in outbox.drain::<ChangeFormPort>(&TECHNIQUE_EXECUTION) {
        let mut wanted = submitted.value.character;
        let Ok((mut form, skin)) = worn.get_mut(submitted.scope) else {
            warn!(
                "extension entry {} asked {:?} to wear `{wanted}`, and it wears no character",
                submitted.entry, submitted.scope
            );
            continue;
        };
        if submitted.value.toggle_skin {
            // A skin toggle must not change the body or its kit. Use the same
            // wear operation as an explicit skin change or removal.
            let owned_skin = cast.get().and_then(|cast| cast.get(&wanted))
                .is_some_and(|look| look.skin_of.as_ref() == Some(form.character()));
            if !owned_skin {
                warn!("extension entry {} asked to toggle `{wanted}`, which is not a skin of `{}`", submitted.entry, form.id());
                continue;
            }
            if skin.is_some_and(|skin| skin.id() == wanted.as_str()) {
                wanted = form.id().to_owned();
            }
        }
        let same_character = character_of(cast.get(), form.id()) == character_of(cast.get(), &wanted);
        if !same_character {
            warn!(
                "extension entry {} asked a body wearing `{}` to wear `{wanted}`, which is not a look of \
                 the same character; a special changes a form, never who the fighter is",
                submitted.entry,
                form.id()
            );
            continue;
        }
        if let Err(refusal) = ambition_combat::wear::wear_look(
            &mut commands,
            submitted.scope,
            &CharacterId::new(wanted.as_str()),
            cast.get(),
            &sprite_content,
            authored.as_deref(),
            &mut form,
            skin,
        ) {
            warn!("extension entry {} asked for a change of form: {refusal}", submitted.entry);
        }
    }
}
