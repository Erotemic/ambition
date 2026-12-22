//! Costumes: clothes a participant wears, which change only how a body looks.
//!
//! A costume is a catalog item ([`ItemCategory::Costume`]) that gives each
//! character that can wear it a look ([`ItemMeta::looks`]). The one record of
//! what is worn is [`ParticipantCostumes`], by participant: it outlives the
//! body, so a costume stays through a respawn, a change of form and a load of
//! the save. The look on the body ([`WornSkin`]) follows it each tick
//! ([`dress_participants`]). A skin that is no costume's look (a Smash skin, a
//! special's) is not this module's to put on or take off.
//!
//! [`ItemCategory::Costume`]: ambition_items::ItemCategory::Costume
//! [`ItemMeta::looks`]: ambition_items::ItemMeta::looks

use std::collections::BTreeMap;

use ambition_characters::actor::{CharacterForm, WornSkin};
use ambition_characters::control::{DrivingParticipant, PlayerSlot};
use ambition_items::{Item, ItemEquipRequested, ItemStowRequested, OwnedItems, Stowed};
use ambition_persistence::save_data::{DurableSection, SectionRead};
use ambition_platformer2d_core::replay_messages::ReplayMessageReader;
use ambition_platformer2d_shared_tangle::authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use bevy::prelude::*;

/// The costume each participant wears, by item id. An id, not a catalog index,
/// so a content reload and a save keep it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ParticipantCostumes(BTreeMap<PlayerSlot, String>);

impl ParticipantCostumes {
    /// The id of the costume `participant` wears.
    pub fn worn_by(&self, participant: PlayerSlot) -> Option<&str> {
        self.0.get(&participant).map(String::as_str)
    }

    /// `participant` wears the costume `id`, or none.
    pub fn set(&mut self, participant: PlayerSlot, id: Option<String>) {
        match id {
            Some(id) => self.0.insert(participant, id),
            None => self.0.remove(&participant),
        };
    }

    /// Entity-free value projection.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u64};
        let mut bytes = Vec::new();
        for (participant, id) in &self.0 {
            put_u64(&mut bytes, u64::from(participant.0));
            put_u64(&mut bytes, id.len() as u64);
            bytes.extend_from_slice(id.as_bytes());
        }
        checksum_bytes(&bytes)
    }
}

/// Does the party have `item`, or does god mode's Every Item give it?
pub(crate) fn owns(world: &World, item: Item) -> bool {
    world.get_resource::<ambition_platformer2d_core::DeveloperPowers>().is_some_and(|powers| powers.every_item)
        || world.get_resource::<OwnedItems>().is_some_and(|bag| bag.has(item))
}

/// `participant` wears the costume `item`, or takes its costume off.
pub(crate) fn wear(world: &mut World, participant: PlayerSlot, item: Option<Item>) {
    let id = item.and_then(|item| ambition_items::item_catalog(world).id(item)).map(str::to_owned);
    if let Some(mut costumes) = world.get_resource_mut::<ParticipantCostumes>() {
        costumes.set(participant, id);
    }
}

/// Wear or take off what a menu asked for. (sim)
///
/// Of one participant's requests on one tick, a costume put on wins over one
/// taken off. A costume that is not owned is refused with a log.
pub fn apply_costume_requests(
    mut equips: ReplayMessageReader<ItemEquipRequested>,
    mut stows: ReplayMessageReader<ItemStowRequested>,
    items: ambition_items::ItemCatalogRead,
    owned: Res<OwnedItems>,
    powers: Option<Res<ambition_platformer2d_core::DeveloperPowers>>,
    mut costumes: ResMut<ParticipantCostumes>,
) {
    let catalog = items.get();
    let every_item = powers.is_some_and(|powers| powers.every_item);
    for stow in stows.read().filter(|stow| stow.what == Stowed::Costume) {
        costumes.set(stow.participant, None);
    }
    for equip in equips.read().filter(|equip| catalog.is_costume(equip.item)) {
        if !every_item && !owned.has(equip.item) {
            warn!(target: "crate::costumes", "{:?} asked to wear {:?}, and it is not owned", equip.participant, equip.item);
            continue;
        }
        costumes.set(equip.participant, catalog.id(equip.item).map(str::to_owned));
    }
}

/// Draw each driven body in the look its participant's costume gives its
/// character. (sim)
///
/// Every tick, with no change gate: a respawn, a possession, a change of form
/// and a restore each give a participant a body that is not dressed yet, and
/// the work is one comparison for each participant.
pub fn dress_participants(
    mut commands: Commands,
    costumes: Res<ParticipantCostumes>,
    items: ambition_items::ItemCatalogRead,
    bodies: Query<(Entity, &DrivingParticipant, &CharacterForm, Option<&WornSkin>)>,
) {
    let catalog = items.get();
    for (body, driver, form, skin) in &bodies {
        let worn = skin.map(WornSkin::id);
        if worn.is_some_and(|look| !catalog.is_costume_look(look)) {
            continue;
        }
        let due = costumes
            .worn_by(driver.0)
            .and_then(|id| catalog.item(id))
            .and_then(|item| catalog.costume_look(item, form.id()));
        if due == worn {
            continue;
        }
        match due {
            Some(look) => commands.entity(body).try_insert(WornSkin(look.into())),
            None => commands.entity(body).try_remove::<WornSkin>(),
        };
    }
}

/// The costumes in the durable save, by seat number.
pub struct CostumesSection;

impl DurableSection for CostumesSection {
    const KEY: &'static str = "items.costumes";
    type Value = BTreeMap<u8, String>;
}

fn mirror(In(saved): In<Option<BTreeMap<u8, String>>>, costumes: Res<ParticipantCostumes>) -> Option<BTreeMap<u8, String>> {
    if saved.is_none() && costumes.0.is_empty() {
        return None;
    }
    let now = costumes.0.iter().map(|(participant, id)| (participant.0, id.clone())).collect();
    (saved.as_ref() != Some(&now)).then_some(now)
}

fn restore(In(saved): In<SectionRead<BTreeMap<u8, String>>>, mut costumes: ResMut<ParticipantCostumes>) {
    let SectionRead::Read(saved) = saved else { return };
    let saved = ParticipantCostumes(saved.into_iter().map(|(seat, id)| (PlayerSlot(seat), id)).collect());
    costumes.set_if_neq(saved);
}

const DOMAIN: &str = "costume";

const COSTUME: ParamSpec = ParamSpec {
    name: "costume",
    kind: ParamKind::Name,
    summary: "the item id of a costume (`scoutbow`)",
};

fn costume_named(world: &World, arg: &AuthoredArg) -> Result<Item, String> {
    let name = arg.as_name().ok_or("`costume` must be a name")?;
    let catalog = ambition_items::item_catalog(world);
    catalog
        .item_by_dialog_id(name)
        .filter(|item| catalog.is_costume(*item))
        .ok_or_else(|| format!("no costume is named `{name}` in this composition's catalog"))
}

/// The participants an authored line dresses: each one that drives a body in
/// the asking room, or in any room when the line is asked from none.
fn participants(world: &mut World, context: &CommandContext) -> Vec<PlayerSlot> {
    use ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance;
    let mut bodies = world.query::<(&DrivingParticipant, Option<&InRoomInstance>)>();
    bodies
        .iter(world)
        .filter(|(_, room)| context.room.is_none() || room.is_none_or(|room| Some(room.0) == context.room))
        .map(|(driver, _)| driver.0)
        .collect()
}

/// A scene puts a costume on: it does not ask the bag, because the grant of
/// the same conversation can land on a later tick.
fn wear_line(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    match costume_named(world, &args[0]) {
        Ok(item) => {
            for participant in participants(world, context) {
                wear(world, participant, Some(item));
            }
            CommandOutcome::Done
        }
        Err(why) => CommandOutcome::refused(why),
    }
}

fn take_off_line(world: &mut World, _args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    for participant in participants(world, context) {
        wear(world, participant, None);
    }
    CommandOutcome::Done
}

fn worn_line(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let item = match costume_named(world, &args[0]) {
        Ok(item) => item,
        Err(why) => return ConditionOutcome::unanswerable(why),
    };
    let id = ambition_items::item_catalog(world).id(item);
    let worn = world.get_resource::<ParticipantCostumes>().is_some_and(|costumes| costumes.0.values().any(|worn| Some(worn.as_str()) == id));
    ConditionOutcome::from_bool(worn, || WhyNot::new("costume.worn", id.unwrap_or_default(), "no participant wears it"))
}

/// The costumes' state, their save section and their authored vocabulary. The
/// world schedule runs the appliers with the other item requests.
pub struct CostumesPlugin;

impl Plugin for CostumesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ParticipantCostumes>();
        ambition_platformer2d_shared_tangle::lifecycle::DurableSectionApp::durable_section::<CostumesSection, _, _>(app, mirror, restore);
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new(DOMAIN, "wear"),
                summary: "each player in the asking room wears the costume",
                params: &[COSTUME],
            },
            wear_line,
        );
        app.publish_command(
            CommandDescriptor {
                id: CommandId::new(DOMAIN, "take_off"),
                summary: "each player in the asking room takes its costume off",
                params: &[],
            },
            take_off_line,
        );
        app.publish_condition(
            ConditionDescriptor {
                id: ConditionId::new(DOMAIN, "worn"),
                summary: "true while a player wears the costume",
                params: &[COSTUME],
            },
            worn_line,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_items::{ItemCatalog, ItemCategory, ItemMeta};

    fn costume(id: &str, looks: &[(&str, &str)]) -> ItemMeta {
        let mut row: ItemMeta = ambition_items::test_item_catalog().meta(ambition_items::test_item("fieldsurvey")).unwrap().clone();
        row.id = id.into();
        row.category = ItemCategory::Costume;
        row.looks = looks.iter().map(|(who, look)| (who.to_string(), look.to_string())).collect();
        row
    }

    fn app() -> (App, Entity) {
        let mut app = App::new();
        let catalog = ItemCatalog::from_rows(vec![costume("bow", &[("scout", "scout_bow")]), costume("pirate", &[("scout", "scout_pirate")])]);
        let mut bag = OwnedItems::default();
        bag.grant(&catalog, catalog.item("bow").unwrap(), 1);
        app.insert_resource(catalog).insert_resource(bag).init_resource::<ParticipantCostumes>();
        app.add_message::<ItemEquipRequested>().add_message::<ItemStowRequested>();
        app.add_systems(Update, (apply_costume_requests, dress_participants).chain());
        let body = app.world_mut().spawn((CharacterForm::new("scout"), DrivingParticipant(PlayerSlot(0)))).id();
        (app, body)
    }

    fn look(app: &App, body: Entity) -> Option<String> {
        app.world().get::<WornSkin>(body).map(|skin| skin.id().to_owned())
    }

    fn equip(app: &mut App, id: &str) {
        let item = app.world().resource::<ItemCatalog>().item(id).unwrap();
        app.world_mut().write_message(ItemEquipRequested { participant: PlayerSlot(0), item });
        app.update();
    }

    #[test]
    fn a_costume_goes_on_comes_off_and_is_refused_when_not_owned() {
        let (mut app, body) = app();
        equip(&mut app, "pirate");
        assert_eq!(look(&app, body), None, "the pirate costume is not owned");
        equip(&mut app, "bow");
        assert_eq!(look(&app, body).as_deref(), Some("scout_bow"));
        app.world_mut().write_message(ItemStowRequested { participant: PlayerSlot(0), what: Stowed::Hand });
        app.update();
        assert_eq!(look(&app, body).as_deref(), Some("scout_bow"), "an emptied hand keeps the costume");
        app.world_mut().write_message(ItemStowRequested { participant: PlayerSlot(0), what: Stowed::Costume });
        app.update();
        assert_eq!(look(&app, body), None);
    }

    /// The costume is the participant's: a new body is dressed, a form that
    /// has no look of it is not, and another owner's skin is left alone.
    #[test]
    fn a_costume_follows_the_participant_and_leaves_other_skins_alone() {
        let (mut app, body) = app();
        equip(&mut app, "bow");
        *app.world_mut().get_mut::<CharacterForm>(body).unwrap() = CharacterForm::new("dog");
        app.update();
        assert_eq!(look(&app, body), None, "the dog has no bow");
        app.world_mut().despawn(body);
        let reborn = app.world_mut().spawn((CharacterForm::new("scout"), DrivingParticipant(PlayerSlot(0)))).id();
        let match_skin = app
            .world_mut()
            .spawn((CharacterForm::new("scout"), DrivingParticipant(PlayerSlot(1)), WornSkin("scout_ember".into())))
            .id();
        app.update();
        assert_eq!(look(&app, reborn).as_deref(), Some("scout_bow"));
        assert_eq!(look(&app, match_skin).as_deref(), Some("scout_ember"));
    }
}
