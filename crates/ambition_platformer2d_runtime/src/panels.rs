//! Open panels (`ambition_platformer2d_world::panels`) as simulation state.
//!
//! A panel is an activity (`panel.<id>`) that a body has a seat at
//! ([`crate::activity_seat`]). So the world goes on, the body's player presses
//! in its `ControlFrame`, and a hit or a walk away closes the panel. The rows
//! are worked out from the file, the save, the bag and the purse each time
//! ([`view_of`]); only the cursor and the last row taken are state.
//!
//! A drawer reads [`PanelViews`] and presses with [`PanelPress`].

use std::borrow::Cow;
use std::collections::BTreeMap;

use ambition_authored_logic::{
    AuthoredArg, AuthoredAsk, CommandCatalog, CommandContext, CommandDescriptor, CommandId, CommandOutcome, ConditionCatalog,
    ConditionOutcome, ParamKind, ParamSpec, PublishCommand as _, RoleBindings, RunAuthoredCommand,
};
use ambition_characters::actor::BodyWallet;
use ambition_characters::control::{DrivingParticipant, PlayerSlot, SeatActivityPresses, SlotControls};
use ambition_extension_host::{ExtensionAppExt as _, ExtensionOutbox, LowersIn};
use ambition_extension_sdk::phases::ACTOR_THINK;
use ambition_input::{InputParticipant, ParticipantContexts, SeatMenuFrames};
use ambition_items::transaction::{ExchangeRefusal, InventoryExchange, ItemAmount};
use ambition_platformer2d_core::snapshot::{put_bytes, Reader, RollbackRegistrar, SnapshotState};
use ambition_platformer2d_shared_tangle::lifecycle::object_scope_room;
use ambition_platformer2d_shared_tangle::sim_id::SimId;
use ambition_platformer2d_world::panels::{activity, PanelFile, PanelKind, PanelPress, PanelRow, PanelRowState, PanelRowView, PanelSpec, PanelTrade, PanelView, PanelViews, LEFT};
use ambition_platformer2d_world::scoped_rules::{ActiveRoom, DeclaredRules};
use ambition_world_port::panel::{OpenPanelPort, OpenPanelRequest, PanelChosen, PanelChosenPort};
use bevy::prelude::*;

use crate::activity_seat::{driven_body, take_seat, AtActivity, ACTIVITY_CONTEXT};

/// The panel that this body has open. It lives and ends with the body's seat.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct OpenPanel {
    pub panel: String,
    /// The number of the row under the cursor, in the rows of the file. The
    /// row can be absent now; the cursor is then on the next one.
    pub cursor: u32,
    /// The last row that was taken.
    pub last: Option<String>,
    /// The panel as a script gave it, in place of the one in the file.
    pub given: Option<OpenPanelRequest>,
}

/// What the player of this body did at a panel, which the scripts have not
/// heard yet.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct PanelChoices {
    rows: Vec<PanelChosen>,
}

ambition_extension_sdk::port_record! {
    OpenPanel { panel: String, cursor: u32, last: Option<String>, given: Option<OpenPanelRequest> }
}
ambition_extension_sdk::port_record! { PanelChoices { rows: Vec<PanelChosen> } }

macro_rules! snapshot_as_record {
    ($($state:ty),*) => {$(
        impl SnapshotState for $state {
            fn encode(&self, out: &mut Vec<u8>) {
                let mut bytes = Vec::new();
                ambition_extension_sdk::structure::put(self, &mut bytes);
                put_bytes(out, &bytes);
            }
            fn decode(reader: &mut Reader<'_>) -> Option<Self> {
                ambition_extension_sdk::wire::decode_all(reader.bytes()?, ambition_extension_sdk::structure::read).ok()
            }
        }
    )*};
}
snapshot_as_record!(OpenPanel, PanelChoices);

pub(crate) fn register_rollback_state(registrar: &mut impl RollbackRegistrar) {
    registrar.rollback_component_canonical::<OpenPanel>("ambition_platformer2d_runtime", "panel.open");
    registrar.rollback_component_canonical::<PanelChoices>("ambition_platformer2d_runtime", "panel.choices");
}

/// The panels of the game whose room `body` is in.
fn panels_at(world: &World, body: Entity) -> Option<&PanelFile> {
    let spec = ambition_platformer2d_world::rooms::live_room_spec_of(world, body);
    let room = spec.map_or(ActiveRoom::NoRoom, |spec| ActiveRoom::live(spec.metadata.mode.as_deref()));
    world.get_resource::<DeclaredRules<PanelFile>>()?.governing(room)
}

fn spec_of<'a>(world: &'a World, body: Entity, open: &OpenPanel) -> Option<Cow<'a, PanelSpec>> {
    match &open.given {
        Some(given) => spec_of_given(given).ok().map(Cow::Owned),
        None => panels_at(world, body)?.0.get(&open.panel).map(Cow::Borrowed),
    }
}

/// The panel that a script gives, as a file would state it.
fn spec_of_given(given: &OpenPanelRequest) -> Result<PanelSpec, String> {
    fn items(lines: &[ambition_world_port::inventory::ItemAmount]) -> Result<BTreeMap<String, u32>, String> {
        let mut sum = BTreeMap::<String, u32>::new();
        for line in lines {
            if line.count == 0 {
                return Err(format!("The count for `{}` must be positive.", line.id));
            }
            let total = sum.entry(line.id.clone()).or_default();
            *total = total.checked_add(line.count)
                .ok_or_else(|| format!("The total for `{}` exceeds u32.", line.id))?;
        }
        Ok(sum)
    }

    let mut rows = Vec::with_capacity(given.rows.len());
    for row in &given.rows {
        rows.push(PanelRow {
            key: row.key.clone(),
            text: row.text.clone(),
            detail: row.detail.clone(),
            icon: row.icon.clone(),
            off: row.off.clone(),
            closes: row.closes,
            trade: PanelTrade {
                pay_coins: row.trade.pay_coins,
                receive_coins: row.trade.receive_coins,
                costs: items(&row.trade.costs)?,
                grants: items(&row.trade.grants)?,
            },
            ..default()
        });
    }
    Ok(PanelSpec {
        title: given.title.clone(),
        kind: if given.columns == 1 { PanelKind::List } else { PanelKind::Grid { columns: u8::try_from(given.columns).unwrap_or(0) } },
        text: given.text.clone(),
        purse: given.purse,
        rows,
        ..default()
    })
}

/// `@initiator` and `@self`: the body that opened the panel.
fn roles(world: &World, body: Entity) -> RoleBindings {
    let roles = RoleBindings::default();
    match world.get::<SimId>(body) {
        Some(id) => roles.bind("initiator", id.clone()).bind("self", id.clone()).in_room(object_scope_room(world, body)),
        None => roles,
    }
}

fn asked_by(panel: &str) -> AuthoredAsk {
    AuthoredAsk::new("panel", panel)
}

fn holds(world: &World, body: Entity, panel: &str, line: &str) -> bool {
    let Some(catalog) = world.get_resource::<ConditionCatalog>() else { return false };
    let Ok(question) = catalog.prepare_line(line) else { return false };
    let Ok(question) = question.bound(&roles(world, body)) else { return false };
    matches!(catalog.ask(world, &question, object_scope_room(world, body), &asked_by(panel)), ConditionOutcome::Satisfied)
}

/// The world value that counts how many of a row with a `stock` were taken.
pub fn stock_key(panel: &str, row: &str) -> String {
    format!("panel.{panel}.{row}")
}

fn taken(world: &World, panel: &str, row: &str) -> u32 {
    match crate::world_values::value_as_read(world, &stock_key(panel, row)) {
        Some((ambition_extension_sdk::script::ScriptValue::Int(count), _)) => u32::try_from(count).unwrap_or(0),
        _ => 0,
    }
}

fn exchange_of(world: &World, row: &PanelRow) -> Result<InventoryExchange, String> {
    let catalog = ambition_items::item_catalog(world);
    let lines = |items: &BTreeMap<String, u32>| {
        let line = |(id, count): (&String, &u32)| {
            let item = catalog.item_by_id(id).filter(|item| catalog.is_real(*item)).ok_or_else(|| format!("there is no item `{id}`"))?;
            Ok(ItemAmount { item, count: *count })
        };
        items.iter().map(line).collect::<Result<Vec<_>, String>>()
    };
    Ok(InventoryExchange {
        costs: lines(&row.trade.costs)?,
        grants: lines(&row.trade.grants)?,
        pay_coins: row.trade.pay_coins,
        receive_coins: row.trade.receive_coins,
    })
}

/// Why the row can not be taken now, in the words that the player reads.
fn refusal(world: &World, body: Entity, row: &PanelRow, left: Option<u32>) -> Option<String> {
    if !row.off.is_empty() {
        return Some(row.off.clone());
    }
    if left == Some(0) {
        return Some("Sold out".into());
    }
    if row.trade.is_empty() {
        return None;
    }
    let exchange = match exchange_of(world, row) {
        Ok(exchange) => exchange,
        Err(why) => return Some(why),
    };
    let catalog = ambition_items::item_catalog(world);
    let bag = world.get_resource::<ambition_items::OwnedItems>()?;
    let wallet = world.get::<BodyWallet>(body);
    let name = |item| catalog.meta(item).map_or_else(String::new, |meta| meta.display_name.clone());
    Some(match exchange.check(catalog, bag, wallet).err()? {
        ExchangeRefusal::InsufficientFunds => {
            let missing = i64::from(exchange.pay_coins) - i64::from(wallet.map_or(0, |wallet| wallet.balance));
            format!("You need {missing} more {}", if missing == 1 { "coin" } else { "coins" })
        }
        ExchangeRefusal::InsufficientItems(item) => format!("You need: {}", name(item)),
        ExchangeRefusal::StackFull(_) => "You can carry no more".into(),
        ExchangeRefusal::MissingWallet => "You have no purse".into(),
        ExchangeRefusal::WalletOverflow => "Your purse is full".into(),
        ExchangeRefusal::InvalidQuantity | ExchangeRefusal::UnknownItem(_) => "Not for sale".into(),
    })
}

fn icon_of(world: &World, row: &PanelRow) -> Option<String> {
    let of_item = |id: &str| {
        let catalog = ambition_items::item_catalog(world);
        catalog.icon(catalog.item_by_id(id)?).map(str::to_owned)
    };
    match row.icon.strip_prefix("item.") {
        Some(id) => of_item(id),
        None if !row.icon.is_empty() => Some(row.icon.clone()),
        None => match row.trade.grants.keys().next() {
            Some(id) if row.trade.grants.len() == 1 => of_item(id),
            _ => None,
        },
    }
}

/// The panel that `body` has open, as its player sees it now.
pub fn view_of(world: &World, body: Entity) -> Option<PanelView> {
    let open = world.get::<OpenPanel>(body)?;
    let spec = spec_of(world, body, open)?;
    let rows: Vec<PanelRowView> = spec
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.when.is_empty() || holds(world, body, &open.panel, &row.when))
        .map(|(number, row)| {
            let left = (row.stock > 0).then(|| row.stock.saturating_sub(taken(world, &open.panel, &row.key)));
            PanelRowView {
                number: number as u16,
                key: row.key.clone(),
                text: row.text.clone(),
                detail: row.detail.clone(),
                icon: icon_of(world, row),
                price: i32::try_from(i64::from(row.trade.pay_coins) - i64::from(row.trade.receive_coins)).unwrap_or(i32::MAX),
                left,
                state: refusal(world, body, row, left).map_or(PanelRowState::Open, PanelRowState::Off),
            }
        })
        .collect();
    let cursor = rows.iter().position(|row| u32::from(row.number) >= open.cursor).unwrap_or(rows.len().saturating_sub(1));
    Some(PanelView {
        panel: open.panel.clone(),
        title: spec.title.clone(),
        kind: spec.kind,
        text: spec.text.clone(),
        portrait: (!spec.portrait.is_empty()).then(|| spec.portrait.clone()),
        purse: spec.purse.then(|| world.get::<BodyWallet>(body).map_or(0, |wallet| wallet.balance)),
        rows,
        cursor,
    })
}

/// Open the panel `id` of the file for `body`, or say why not. It takes the
/// place of a panel that the body has open.
pub fn open_panel(world: &mut World, body: Entity, id: &str) -> Result<(), String> {
    require_panel(world, body, id)?;
    seat_at_panel(world, body, OpenPanel { panel: id.to_owned(), ..default() })
}

fn require_panel(world: &World, body: Entity, id: &str) -> Result<(), String> {
    match panels_at(world, body) {
        Some(file) if file.0.contains_key(id) => Ok(()),
        Some(file) => Err(format!("there is no panel `{id}`; this game has {:?}", file.0.keys().collect::<Vec<_>>())),
        None => Err(format!("there is no panel `{id}`: this game states none")),
    }
}

/// Open the panel that a script gives, or change its rows while it is open.
fn open_given(world: &mut World, body: Entity, given: OpenPanelRequest) -> Result<(), String> {
    let panel = given.panel.clone();
    let rows = if given.rows.is_empty() {
        require_panel(world, body, &panel)?;
        None
    } else {
        let problems = spec_of_given(&given)?.problems_as(&panel);
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        Some(given)
    };
    if let Some(mut open) = world.get_mut::<OpenPanel>(body).filter(|open| open.panel == panel) {
        open.given = rows;
        return Ok(());
    }
    seat_at_panel(world, body, OpenPanel { panel, given: rows, ..default() })
}

fn seat_at_panel(world: &mut World, body: Entity, open: OpenPanel) -> Result<(), String> {
    let seat = world.get::<DrivingParticipant>(body).ok_or("no player drives the body")?.0 .0;
    if world.get::<OpenPanel>(body).is_some() {
        close_panel(world, body);
    }
    take_seat(world, body, &activity(&open.panel), seat)?;
    world.entity_mut(body).insert(open);
    Ok(())
}

/// Tell the scripts of `body`, on the next tick.
fn tell(world: &mut World, body: Entity, panel: &str, key: &str) {
    let news = PanelChosen { panel: panel.to_owned(), key: key.to_owned() };
    world.entity_mut(body).entry::<PanelChoices>().or_default().into_mut().rows.push(news);
}

fn queue_choices(world: &mut World) {
    let mut told: Vec<(String, Entity)> =
        world.query_filtered::<(Entity, &SimId), With<PanelChoices>>().iter(world).map(|(body, id)| (id.as_str().to_owned(), body)).collect();
    told.sort();
    for (_, body) in told {
        let Some(choices) = world.entity_mut(body).take::<PanelChoices>() else { continue };
        let mut invocations = world.resource_mut::<ambition_extension_host::ExtensionInvocations>();
        for choice in choices.rows {
            invocations.trigger::<PanelChosenPort>(&ACTOR_THINK, choice.panel.clone(), body, None, false, choice);
        }
    }
}

fn lower_open_panel<L: LowersIn>(world: &mut World) {
    let asked = world.resource_mut::<ExtensionOutbox>().drain::<OpenPanelPort>(&L::PHASE);
    for submitted in asked {
        let body = match submitted.value.body.as_str() {
            "" => Ok(submitted.scope),
            id => ambition_platformer2d_items::inventory::party_body(world, submitted.scope, id),
        };
        if let Err(why) = body.map_err(str::to_owned).and_then(|body| open_given(world, body, submitted.value)) {
            warn!("{}: `open_panel` is refused: {why}", submitted.entry);
        }
    }
}

/// The ports of the panels.
pub(crate) fn install_ports(app: &mut App) {
    ambition_extension_host::install_submitted_request_in_body_phases!(app, OpenPanelPort, "ambition_platformer2d_runtime", lower_open_panel);
    app.install_extension_trigger::<PanelChosenPort, _>(
        ACTOR_THINK,
        "ambition_platformer2d_runtime",
        queue_choices.run_if(any_with_component::<PanelChoices>),
    );
}

/// Close the panel of `body`, and record how it ended.
pub fn close_panel(world: &mut World, body: Entity) {
    let Some(open) = world.entity_mut(body).take::<OpenPanel>() else { return };
    let own = activity(&open.panel);
    if world.get::<AtActivity>(body).is_some_and(|claim| claim.activity == own) {
        world.entity_mut(body).remove::<AtActivity>();
    }
    tell(world, body, &open.panel, LEFT);
    let room = object_scope_room(world, body);
    if let Err(why) = crate::activities::record_end(world, &own, open.last.as_deref().unwrap_or(LEFT), room, None) {
        warn!("the panel `{}` closed, and its end is not recorded: {why}", open.panel);
    }
}

/// Take the row `number`: the exchange, the stock, the command. A row that is
/// `Off` or absent does nothing.
fn take_row(world: &mut World, body: Entity, view: &PanelView, number: u16) {
    let Some(shown) = view.rows.iter().find(|row| row.number == number && row.state == PanelRowState::Open) else { return };
    let Some(open) = world.get::<OpenPanel>(body) else { return };
    let Some(row) = spec_of(world, body, open).and_then(|spec| spec.rows.get(usize::from(number)).cloned()) else { return };
    let key = stock_key(&view.panel, &row.key);
    use ambition_platformer2d_items::committed_bag::{admit_sale, proposing_room, BagAdmission};
    if (shown.left.is_some() || !row.trade.is_empty()) && proposing_room(world, body).is_some() {
        let Ok(exchange) = exchange_of(world, &row) else { return };
        let sale = PanelSale { panel: view.panel.clone(), stock: shown.left.map(|_| key), row };
        let retention = ambition_platformer2d_items::pickup::BagChangeRetention::NarrativeFacts;
        match admit_sale(world, body, &exchange, retention, Some(std::sync::Arc::new(sale))) {
            BagAdmission::Held => {}
            BagAdmission::Refused(why) => warn!("the purchase was refused: {why}"),
            BagAdmission::Immediate => unreachable!("the buyer has a proposing room"),
        }
        return;
    }
    // A local purchase can check both parts before it changes either.
    let stock = if shown.left.is_some() {
        let Ok(write) = crate::world_values::prepare_stock(world, &key, row.stock) else { return };
        Some(write)
    } else {
        None
    };
    if !row.trade.is_empty() {
        let Ok(exchange) = exchange_of(world, &row) else { return };
        if let Err(why) = ambition_platformer2d_items::narrative::strike_deal(world, body, &exchange) {
            warn!("the exchange for row `{key}` was refused ({why})");
            return;
        }
    }
    if let Some(write) = stock {
        write.commit(world, &key);
    }
    complete_row(world, body, &view.panel, &row);
}

#[derive(Debug)]
struct PanelSale {
    panel: String,
    stock: Option<String>,
    row: PanelRow,
}

impl ambition_platformer2d_items::committed_bag::ExchangeClaim for PanelSale {
    fn stock_key(&self) -> Option<&str> { self.stock.as_deref() }

    fn check(&self, world: &World) -> Result<(), &'static str> {
        if let Some(key) = &self.stock {
            crate::world_values::prepare_stock(world, key, self.row.stock)?;
        }
        Ok(())
    }

    fn commit(&self, world: &mut World) {
        if let Some(key) = &self.stock {
            crate::world_values::commit_stock(world, key);
        }
    }

    fn deliver(&self, world: &mut World, body: Entity) {
        complete_row(world, body, &self.panel, &self.row);
    }
}

fn complete_row(world: &mut World, body: Entity, panel: &str, row: &PanelRow) {
    let current = world.get::<OpenPanel>(body).is_some_and(|open| open.panel == panel);
    if let Some(mut open) = world.get_mut::<OpenPanel>(body).filter(|_| current) {
        open.last = Some(row.key.clone());
    }
    tell(world, body, panel, &row.key);
    if !row.run.is_empty() {
        run(world, body, panel, &row.run);
    }
    if current && row.closes {
        close_panel(world, body);
    }
}

fn run(world: &mut World, body: Entity, panel: &str, line: &str) {
    let room = object_scope_room(world, body);
    let prepared = world
        .get_resource::<CommandCatalog>()
        .ok_or_else(|| "this game publishes no commands".to_owned())
        .and_then(|catalog| catalog.prepare_line(line).map_err(|problem| problem.to_string()))
        .and_then(|command| command.bound(&roles(world, body)));
    match prepared {
        Ok(command) => {
            world.write_message(RunAuthoredCommand::prepared(&command, asked_by(panel)).in_room(room));
        }
        Err(problem) => warn!("the panel `{panel}`: {line:?}: {problem}"),
    }
}

/// Where the cursor goes from the row `at` of `count`.
fn stepped(at: usize, count: usize, columns: usize, right: i8, down: i8) -> usize {
    if count == 0 {
        return 0;
    }
    let turn = |by: i8| (at as i64 + i64::from(by)).rem_euclid(count as i64) as usize;
    if columns <= 1 {
        return turn(down);
    }
    if right != 0 {
        return turn(right);
    }
    let to = at as i64 + i64::from(down) * columns as i64;
    if to < 0 || (to >= count as i64 && at / columns == (count - 1) / columns) { at } else { (to as usize).min(count - 1) }
}

/// Read the press of each player at a panel, in the order of their seats. A
/// panel whose body lost its seat closes.
fn play_panels(world: &mut World) {
    let mut open: Vec<(PlayerSlot, Entity)> = world
        .query_filtered::<(Entity, &DrivingParticipant), With<OpenPanel>>()
        .iter(world)
        .map(|(body, driver)| (driver.0, body))
        .collect();
    open.sort_by_key(|(slot, _)| slot.0);
    let undriven: Vec<Entity> = world.query_filtered::<Entity, (With<OpenPanel>, Without<DrivingParticipant>)>().iter(world).collect();
    for body in undriven {
        close_panel(world, body);
    }
    for (slot, body) in open {
        let own = world.get::<OpenPanel>(body).map(|open| activity(&open.panel));
        let seated = world.get::<AtActivity>(body).map(|claim| claim.activity.clone()) == own;
        let Some(view) = view_of(world, body).filter(|_| seated) else {
            close_panel(world, body);
            continue;
        };
        let press = world.resource::<SlotControls>().get(slot).activity;
        let put = |world: &mut World, number: u16| {
            if let Some(mut open) = world.get_mut::<OpenPanel>(body) {
                open.cursor = u32::from(number);
            }
        };
        match PanelPress::of(press) {
            None => {}
            Some(PanelPress::Leave) => close_panel(world, body),
            Some(PanelPress::Step { right, down }) => {
                let to = stepped(view.cursor, view.rows.len(), view.kind.columns(view.rows.len()), right, down);
                if let Some(row) = view.rows.get(to) {
                    put(world, row.number);
                }
            }
            Some(PanelPress::Accept) => {
                if let Some(number) = view.rows.get(view.cursor).map(|row| row.number) {
                    put(world, number);
                    take_row(world, body, &view, number);
                }
            }
            Some(PanelPress::Pick(number)) => {
                if view.rows.iter().any(|row| row.number == number) {
                    put(world, number);
                    take_row(world, body, &view, number);
                }
            }
        }
    }
}

const WHO: ParamSpec = ParamSpec { name: "who", kind: ParamKind::Individual, summary: "a body that a player drives, such as `@initiator`" };
const OPEN_PARAMS: &[ParamSpec] = &[WHO, ParamSpec { name: "panel", kind: ParamKind::Name, summary: "the panel's id in `panels.ron`" }];
const CLOSE_PARAMS: &[ParamSpec] = &[WHO];

fn open_command(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    let Some(id) = args[1].as_name().map(str::to_owned) else {
        return CommandOutcome::refused("`panel.open` takes the id of a panel");
    };
    match driven_body(world, &args[0], context).and_then(|body| open_panel(world, body, &id)) {
        Ok(()) => CommandOutcome::Done,
        Err(why) => CommandOutcome::refused(why),
    }
}

fn close_command(world: &mut World, args: &[AuthoredArg], context: &CommandContext) -> CommandOutcome {
    match driven_body(world, &args[0], context) {
        Ok(body) => {
            close_panel(world, body);
            CommandOutcome::Done
        }
        Err(why) => CommandOutcome::refused(why),
    }
}

fn publish_panel_views(world: &mut World) {
    let mut bodies: Vec<(PlayerSlot, Entity)> = world
        .query_filtered::<(Entity, &DrivingParticipant), With<OpenPanel>>()
        .iter(world)
        .map(|(body, driver)| (driver.0, body))
        .collect();
    bodies.sort_by_key(|(slot, _)| slot.0);
    let views = bodies.into_iter().filter_map(|(slot, body)| Some((slot.0, view_of(world, body)?))).collect();
    world.resource_mut::<PanelViews>().set_if_neq(PanelViews(views));
}

/// The menu buttons of a player at a panel, as presses at it. Reading starts
/// a frame after the panel gets the input, so the press that opened it does
/// not take a row.
fn press_at_the_panel(
    views: Res<PanelViews>,
    frames: Option<Res<SeatMenuFrames>>,
    participants: Query<(&InputParticipant, &ParticipantContexts)>,
    mut presses: ResMut<SeatActivityPresses>,
    mut owned: Local<Vec<u8>>,
) {
    let before = std::mem::take(&mut *owned);
    let Some(frames) = frames else { return };
    for (slot, _) in &views.0 {
        let has_input = participants
            .iter()
            .any(|(participant, contexts)| participant.id.slot() == *slot && contexts.resolved().first() == Some(&ACTIVITY_CONTEXT));
        if !has_input {
            continue;
        }
        owned.push(*slot);
        if !before.contains(slot) {
            continue;
        }
        let frame = frames.for_seat(*slot);
        let (right, down) = (i8::from(frame.right) - i8::from(frame.left), i8::from(frame.down) - i8::from(frame.up));
        let press = if frame.back {
            PanelPress::Leave
        } else if frame.select {
            PanelPress::Accept
        } else if (right, down) != (0, 0) {
            PanelPress::Step { right, down }
        } else {
            continue;
        };
        presses.press(PlayerSlot(*slot), press.press());
    }
}

/// Each problem of `file` that this program can see: an item that is not in
/// the catalog, and a line that is wrong.
pub fn panel_problems(world: &World, file: &PanelFile) -> Vec<String> {
    let mut found = Vec::new();
    for (id, panel) in &file.0 {
        for row in &panel.rows {
            let mut problem = |text: String| found.push(format!("the panel `{id}`, the row `{}`: {text}", row.key));
            if !row.trade.is_empty() && world.contains_resource::<ambition_items::ItemCatalog>() {
                if let Err(why) = exchange_of(world, row) {
                    problem(why);
                }
            }
            if let (false, Some(catalog)) = (row.when.is_empty(), world.get_resource::<ConditionCatalog>()) {
                if let Err(why) = catalog.prepare_line(&row.when) {
                    problem(why.to_string());
                }
            }
            if let (false, Some(catalog)) = (row.run.is_empty(), world.get_resource::<CommandCatalog>()) {
                if let Err(why) = catalog.prepare_line(&row.run) {
                    problem(why.to_string());
                }
            }
        }
    }
    found
}

fn check_declared_panels(world: &mut World) {
    let Some(declared) = world.get_resource::<DeclaredRules<PanelFile>>() else { return };
    let problems: Vec<String> = declared.declared().flat_map(|file| panel_problems(world, file)).collect();
    for problem in problems {
        error!("{problem}");
    }
}

pub(crate) struct PanelsPlugin;

impl Plugin for PanelsPlugin {
    fn build(&self, app: &mut App) {
        use ambition_platformer2d_shared_tangle::schedule::SimScheduleExt as _;
        app.publish_command(
            CommandDescriptor { id: CommandId::new("panel", "open"), summary: "open a panel of `panels.ron` for a player", params: OPEN_PARAMS },
            open_command,
        )
        .publish_command(
            CommandDescriptor { id: CommandId::new("panel", "close"), summary: "close the panel that a player has open", params: CLOSE_PARAMS },
            close_command,
        );
        let sim = app.sim_schedule();
        app.init_resource::<PanelViews>()
            .add_systems(sim, play_panels.run_if(any_with_component::<OpenPanel>).in_set(crate::activity_seat::ActivitySeatSet::Play))
            .add_systems(PostStartup, check_declared_panels)
            .add_systems(
                Update,
                (publish_panel_views, press_at_the_panel)
                    .chain()
                    .run_if(a_panel_is_or_was_open)
                    .after(ambition_input::InputSet::Route)
                    .before(ambition_input::InputSet::Consume),
            );
    }
}

fn a_panel_is_or_was_open(open: Query<(), With<OpenPanel>>, views: Res<PanelViews>) -> bool {
    !open.is_empty() || !views.0.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_cannot_wrap_an_item_cost_to_zero() {
        use ambition_world_port::{inventory::ItemAmount, panel::GivenRow};
        let cost = |count| ItemAmount { id: "key".into(), count };
        let mut row = GivenRow::default();
        row.trade.costs = vec![cost(u32::MAX), cost(1)];
        let mut given = OpenPanelRequest {
            body: String::new(),
            panel: "shop".into(),
            title: "Shop".into(),
            text: String::new(),
            columns: 1,
            purse: false,
            rows: vec![row],
        };
        assert!(spec_of_given(&given).is_err());
        given.rows[0].trade.costs = vec![cost(0), cost(1)];
        assert!(spec_of_given(&given).is_err());
        given.rows[0].trade.costs = vec![cost(2), cost(1)];
        assert_eq!(spec_of_given(&given).unwrap().rows[0].trade.costs["key"], 3);
    }

    #[test]
    fn the_cursor_turns_in_a_list_and_stops_at_the_edge_of_a_grid() {
        assert_eq!(stepped(0, 3, 1, 0, -1), 2);
        assert_eq!(stepped(1, 3, 1, 1, 0), 1, "a list has no left and right");
        // 0 1 2
        // 3 4
        assert_eq!(stepped(2, 5, 3, 0, 1), 4, "the short row takes the cursor");
        assert_eq!(stepped(1, 5, 3, 0, -1), 1);
        assert_eq!(stepped(4, 5, 3, 0, 1), 4);
        assert_eq!(stepped(4, 5, 3, 1, 0), 0);
        assert_eq!(stepped(0, 0, 3, 1, 0), 0);
    }
}
