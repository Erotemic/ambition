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
use ambition_authored_logic::{
    AuthoredArg, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionDescriptor, ConditionId,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand, PublishCondition, WhyNot,
};
use bevy::prelude::*;
use ambition_characters::actor::PartDye;
use ambition_items::Dyes;

/// The costume each participant wears, by item id. An id, not a catalog index,
/// so a content reload and a save keep it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct ParticipantCostumes {
    worn: BTreeMap<PlayerSlot, String>,
    colors: BTreeMap<PlayerSlot, BTreeMap<String, String>>,
}

impl ParticipantCostumes {
    /// The id of the costume `participant` wears.
    pub fn worn_by(&self, participant: PlayerSlot) -> Option<&str> {
        self.worn.get(&participant).map(String::as_str)
    }

    /// `participant` wears the costume `id`, or none.
    pub fn set(&mut self, participant: PlayerSlot, id: Option<String>) {
        match id {
            Some(id) => self.worn.insert(participant, id),
            None => self.worn.remove(&participant),
        };
    }

    fn dye(&mut self, seat: PlayerSlot, item: &str, color: &str) {
        self.colors.entry(seat).or_default().insert(item.into(), color.into());
    }

    fn color<'a>(&'a self, seat: PlayerSlot, item: &'a ambition_items::ItemMeta) -> Option<&'a str> {
        let default = item.dye.as_deref()?;
        Some(self.colors.get(&seat).and_then(|colors| colors.get(&item.id)).map_or(default, String::as_str))
    }

    /// The picture of each costume of `items` that has one for its dye, as
    /// `seat` has dyed it.
    pub fn dyed_icons(&self, seat: PlayerSlot, items: &ambition_items::ItemCatalog) -> Vec<(Item, String)> {
        let icon = |item| {
            let meta = items.meta(item)?;
            Some((item, meta.dyed_icon.as_deref()?.replace("{dye}", self.color(seat, meta)?)))
        };
        items.items().filter_map(icon).collect()
    }

    /// Entity-free value projection.
    pub fn checksum(&self) -> u64 {
        use ambition_platformer2d_core::snapshot::{checksum_bytes, put_u64};
        let mut bytes = Vec::new();
        put_u64(&mut bytes, self.worn.len() as u64);
        for (participant, id) in &self.worn {
            put_u64(&mut bytes, u64::from(participant.0));
            put_u64(&mut bytes, id.len() as u64);
            bytes.extend_from_slice(id.as_bytes());
        }
        for (seat, colors) in &self.colors {
            for (item, dye) in colors {
                put_u64(&mut bytes, u64::from(seat.0));
                for text in [item, dye] {
                    put_u64(&mut bytes, text.len() as u64);
                    bytes.extend_from_slice(text.as_bytes());
                }
            }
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
    dyes: Option<Res<Dyes>>,
    bodies: Query<(Entity, &DrivingParticipant, &CharacterForm, Option<&WornSkin>, Option<&PartDye>)>,
) {
    let catalog = items.get();
    for (body, driver, form, skin, dye) in &bodies {
        let worn = skin.map(WornSkin::id);
        let other = worn.is_some_and(|look| !catalog.is_costume_look(look));
        let item = costumes.worn_by(driver.0).and_then(|id| catalog.item(id));
        let due = item.and_then(|item| catalog.costume_look(item, form.id()));
        let tint = item.filter(|_| !other && due.is_some()).and_then(|item| {
            let meta = catalog.meta(item)?;
            let palette = dyes.as_deref()?;
            let color = palette.get(costumes.color(driver.0, meta)?)
                .or_else(|| palette.get(meta.dye.as_deref()?))?;
            Some((&meta.dyed_parts, color.color))
        });
        match tint {
            Some((parts, color)) if dye.is_none_or(|old| old.color != color || &old.parts != parts) => {
                commands.entity(body).try_insert(PartDye { parts: parts.clone(), color });
            }
            None if dye.is_some() => { commands.entity(body).try_remove::<PartDye>(); }
            _ => {}
        }
        if other { continue; }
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

type SavedCostumes = BTreeMap<u8, (Option<String>, BTreeMap<String, String>)>;

impl DurableSection for CostumesSection {
    const KEY: &'static str = "items.costumes";
    type Value = SavedCostumes;
}

fn mirror(In(saved): In<Option<SavedCostumes>>, costumes: Res<ParticipantCostumes>) -> Option<SavedCostumes> {
    if saved.is_none() && costumes.worn.is_empty() && costumes.colors.is_empty() {
        return None;
    }
    let mut now = SavedCostumes::new();
    for (seat, item) in &costumes.worn {
        now.entry(seat.0).or_default().0 = Some(item.clone());
    }
    for (seat, colors) in &costumes.colors {
        now.entry(seat.0).or_default().1 = colors.clone();
    }
    (saved.as_ref() != Some(&now)).then_some(now)
}

fn restore(In(saved): In<SectionRead<SavedCostumes>>, mut costumes: ResMut<ParticipantCostumes>) {
    let SectionRead::Read(saved) = saved else { return };
    let mut next = ParticipantCostumes::default();
    for (seat, (item, colors)) in saved {
        next.set(PlayerSlot(seat), item);
        if !colors.is_empty() {
            next.colors.insert(PlayerSlot(seat), colors);
        }
    }
    costumes.set_if_neq(next);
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

const DYE: ParamSpec = ParamSpec { name: "dye", kind: ParamKind::Name, summary: "the dye id" };

fn color_request<'a>(world: &'a World, args: &'a [AuthoredArg]) -> Result<(&'a ambition_items::ItemMeta, &'a str), String> {
    let item = costume_named(world, &args[0])?;
    let meta = ambition_items::item_catalog(world).meta(item).ok_or("No such costume.")?;
    if meta.dye.is_none() { return Err(format!("{} takes no dye.", meta.display_name)); }
    let id = args[1].as_name().ok_or("Supply a dye id.")?;
    let dye = world.get_resource::<Dyes>().and_then(|dyes| dyes.get(id))
        .ok_or_else(|| format!("Unknown dye {id}."))?;
    Ok((meta, &dye.id))
}

fn dye_line(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let (item, color) = match color_request(world, args) {
        Ok((meta, dye)) => (meta.id.clone(), dye.to_string()),
        Err(why) => return CommandOutcome::refused(why),
    };
    let seats = if let Some(who) = args.get(2) {
        use ambition_platformer2d_shared_tangle::{lifecycle::InRoomInstance, sim_id::SimId};
        let mut players = world.query::<(&SimId, &CharacterForm, &DrivingParticipant, Option<&InRoomInstance>)>();
        let mut matches = players.iter(world).filter_map(|(id, form, driver, room)| {
            let here = room.map(|room| room.0);
            let named = who.as_reference() == Some(id) || who.as_name() == Some(form.id());
            (named && who.occupant_room().is_none_or(|target| Some(target) == here)
                && context.room.is_none_or(|target| Some(target) == here)).then_some(driver.0)
        });
        let Some(seat) = matches.next() else {
            return CommandOutcome::refused("The customer must be a player in this room.");
        };
        if matches.next().is_some() {
            return CommandOutcome::refused("Name one customer with a role such as @initiator.");
        }
        vec![seat]
    } else {
        participants(world, context)
    };
    let mut costumes = world.resource_mut::<ParticipantCostumes>();
    for seat in seats { costumes.dye(seat, &item, &color); }
    CommandOutcome::Done
}

fn dyed_line(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let (meta, color) = match color_request(world, args) {
        Ok(request) => request,
        Err(why) => return ConditionOutcome::unanswerable(why),
    };
    let costumes = world.resource::<ParticipantCostumes>();
    let matches = world.iter_entities().filter_map(|entity| entity.get::<DrivingParticipant>())
        .any(|driver| costumes.color(driver.0, meta) == Some(color));
    ConditionOutcome::from_bool(matches, || WhyNot::new("costume.dyed", meta.id.clone(), "no participant has this colour"))
}

fn worn_line(world: &World, args: &[AuthoredArg]) -> ConditionOutcome {
    let item = match costume_named(world, &args[0]) {
        Ok(item) => item,
        Err(why) => return ConditionOutcome::unanswerable(why),
    };
    let id = ambition_items::item_catalog(world).id(item);
    let worn = world.get_resource::<ParticipantCostumes>().is_some_and(|costumes| costumes.worn.values().any(|worn| Some(worn.as_str()) == id));
    ConditionOutcome::from_bool(worn, || WhyNot::new("costume.worn", id.unwrap_or_default(), "no participant wears it"))
}

/// The costumes' state, their save section and their authored vocabulary. The
/// world schedule runs the appliers with the other item requests.
pub struct CostumesPlugin;

impl Plugin for CostumesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ParticipantCostumes>();
        app.publish_command(CommandDescriptor {
            id: CommandId::new(DOMAIN, "dye"),
            summary: "Dye a costume for each player in the asking room.",
            params: &[COSTUME, DYE],
        }, dye_line);
        app.publish_command(CommandDescriptor {
            id: CommandId::new(DOMAIN, "dye_for"),
            summary: "Dye a costume for the player who uses the press.",
            params: &[COSTUME, DYE, ParamSpec { name: "who", kind: ParamKind::Individual, summary: "the customer, usually @initiator" }],
        }, dye_line);
        app.publish_condition(ConditionDescriptor {
            id: ConditionId::new(DOMAIN, "dyed"),
            summary: "True if a player has this colour on the costume.",
            params: &[COSTUME, DYE],
        }, dyed_line);
        ambition_durable_sections::DurableSectionApp::durable_section::<CostumesSection, _, _>(app, mirror, restore);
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
    fn a_dye_stays_with_the_seat_and_costume_across_a_restore() {
        let (mut app, scout) = app();
        let mut tie = costume("tie", &[("scout", "scout_tie")]);
        tie.dye = Some("rose".into());
        tie.dyed_parts.push("knot".into());
        let mut bow = costume("bow", &[("scout", "scout_bow")]);
        bow.dye = Some("rose".into());
        bow.dyed_parts.push("ribbon".into());
        let rose = [255, 63, 116];
        let blue = [63, 125, 255];
        app.insert_resource(ItemCatalog::from_rows(vec![tie, bow]));
        app.insert_resource(Dyes([("rose", rose), ("blue", blue)].into_iter()
            .map(|(name, color)| ambition_items::Dye { id: name.into(), name: name.into(), color }).collect()));
        let friend = app.world_mut().spawn((CharacterForm::new("scout"), DrivingParticipant(PlayerSlot(1)))).id();
        let mut wardrobe = app.world_mut().resource_mut::<ParticipantCostumes>();
        wardrobe.set(PlayerSlot(0), Some("tie".into()));
        wardrobe.set(PlayerSlot(1), Some("bow".into()));
        let plain = wardrobe.checksum();
        wardrobe.dye(PlayerSlot(0), "tie", "blue");
        assert_ne!(wardrobe.checksum(), plain);
        drop(wardrobe);
        use bevy::ecs::system::RunSystemOnce;
        let saved = app.world_mut().run_system_once_with(mirror, None).unwrap();
        app.update();
        assert_eq!(app.world().get::<PartDye>(scout).unwrap().color, blue);
        assert_eq!(app.world().get::<PartDye>(friend).unwrap().color, rose);
        app.world_mut().despawn(scout);
        let replacement = app.world_mut().spawn((CharacterForm::new("scout"), DrivingParticipant(PlayerSlot(0)))).id();
        app.insert_resource(ParticipantCostumes::default());
        app.world_mut().run_system_once_with(restore, SectionRead::Read(saved.unwrap())).unwrap();
        app.update();
        let dye = app.world().get::<PartDye>(replacement).unwrap();
        assert_eq!(dye.parts, ["knot"]);
        assert_eq!(dye.color, blue);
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
